//! The accounts a team plugin declares: listed in Connexions, linked,
//! lent as a short token, unlinked at once, guarded by team and manifest
//! scopes.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use jarvis_protocol::{
    AccountConnector, AccountDecl, AccountId, AccountState, Command, CommandOutcome, ConnectError,
    ConnectionFailure, ConnectionUrl, Lang, Localized, PluginAccounts, PluginId,
};
use parking_lot::Mutex;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

use super::super::ConnectionHost;
use super::fakes::Script;
use super::setup;

const SHORT: &str = "short-access-token";

#[derive(Clone, Copy, Default)]
enum OnCancel {
    #[default]
    Refuse,
    Ignore,
}

#[derive(Default)]
struct Script2 {
    grant: Option<Vec<String>>,
    narrow: bool,
    refuse: bool,
    hold: Option<Arc<Notify>>,
    on_cancel: OnCancel,
    linked_entered: Option<Arc<Notify>>,
    linked_hold: Option<Arc<Notify>>,
    fail_forget: bool,
    fail_token: bool,
    forgets: usize,
}

struct FakeAccounts(Mutex<Script2>);

impl FakeAccounts {
    fn covering(&self, scopes: &[String]) -> bool {
        self.0
            .lock()
            .grant
            .as_ref()
            .is_some_and(|grant| scopes.iter().all(|scope| grant.contains(scope)))
    }
}

#[async_trait]
impl AccountConnector for FakeAccounts {
    async fn linked(
        &self,
        _plugin_id: &PluginId,
        account: &AccountDecl,
    ) -> Result<bool, ConnectError> {
        let (entered, hold) = {
            let mut script = self.0.lock();
            (script.linked_entered.take(), script.linked_hold.take())
        };
        if let Some(entered) = entered {
            entered.notify_one();
        }
        if let Some(hold) = hold {
            hold.notified().await;
        }
        Ok(self.covering(&account.scopes))
    }

    async fn authorize(
        &self,
        _plugin_id: &PluginId,
        account: &AccountDecl,
        _lang: Lang,
        cancel: &CancellationToken,
    ) -> Result<(), ConnectError> {
        let (hold, on_cancel) = {
            let script = self.0.lock();
            (script.hold.clone(), script.on_cancel)
        };
        if let Some(hold) = hold {
            match on_cancel {
                OnCancel::Ignore => hold.notified().await,
                OnCancel::Refuse => {
                    tokio::select! {
                        biased;
                        () = cancel.cancelled() => {
                            return Err(ConnectError::Failed {
                                failure: ConnectionFailure::AuthorizationRefused,
                                detail: "cancelled".to_owned(),
                            });
                        }
                        () = hold.notified() => {}
                    }
                }
            }
        }
        let mut script = self.0.lock();
        if script.refuse {
            return Err(ConnectError::Failed {
                failure: ConnectionFailure::AuthorizationRefused,
                detail: "refused".to_owned(),
            });
        }
        let grant = if script.narrow {
            vec!["read".to_owned()]
        } else {
            account.scopes.clone()
        };
        script.grant = Some(grant);
        Ok(())
    }

    async fn token(
        &self,
        _plugin_id: &PluginId,
        account: &AccountDecl,
    ) -> Result<Option<jarvis_protocol::AccountToken>, ConnectError> {
        if !self.covering(&account.scopes) {
            return Ok(None);
        }
        if self.0.lock().fail_token {
            return Err(ConnectError::Failed {
                failure: ConnectionFailure::Unreachable,
                detail: "no connection".to_owned(),
            });
        }
        Ok(Some(jarvis_protocol::AccountToken {
            account_id: account.id.clone(),
            token: Some(SHORT.to_owned()),
        }))
    }

    async fn forget(
        &self,
        _plugin_id: &PluginId,
        _account_id: &AccountId,
    ) -> Result<(), ConnectError> {
        let mut script = self.0.lock();
        script.forgets += 1;
        if script.fail_forget {
            return Err(ConnectError::Failed {
                failure: ConnectionFailure::VaultUnavailable,
                detail: "refused".to_owned(),
            });
        }
        script.grant = None;
        Ok(())
    }
}

fn decl(scopes: &[&str]) -> AccountDecl {
    AccountDecl {
        id: AccountId::new("echo"),
        name: Localized::en_fr("Echo account", "Compte Écho"),
        authorization_url: ConnectionUrl::parse("https://accounts.example/authorize").unwrap(),
        token_url: ConnectionUrl::parse("https://accounts.example/token").unwrap(),
        client_id: "jarvis-echo".to_owned(),
        scopes: scopes.iter().map(|&scope| scope.to_owned()).collect(),
    }
}

fn host(accounts: &Arc<FakeAccounts>) -> ConnectionHost {
    let holder = setup(Script::default(), Vec::new());
    holder
        .host
        .with_accounts(Arc::clone(accounts) as Arc<dyn AccountConnector>)
}

async fn wait_linked(host: &ConnectionHost) -> AccountState {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    loop {
        let CommandOutcome::Accounts { accounts } =
            host.try_handle(Command::AccountList).await.unwrap()
        else {
            panic!("not an account list");
        };
        let state = accounts[0].state.clone();
        if state != AccountState::Authorizing || tokio::time::Instant::now() > deadline {
            return state;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[tokio::test]
async fn a_team_plugin_account_is_listed_linked_lent_and_unlinked_at_once() {
    let accounts = Arc::new(FakeAccounts(Mutex::new(Script2::default())));
    let host = host(&accounts);
    let plugin = PluginId::new("jarvis.echo");
    host.register_plugin_accounts(&plugin, true, vec![decl(&["read"])]);

    let CommandOutcome::Accounts { accounts: listed } =
        host.try_handle(Command::AccountList).await.unwrap()
    else {
        panic!("not an account list");
    };
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].state, AccountState::Unlinked);
    assert_eq!(listed[0].name.get(Lang::Fr), "Compte Écho");
    let wire = serde_json::to_string(&listed).unwrap();
    assert!(!wire.contains(SHORT), "{wire}");

    let accepted = host
        .try_handle(Command::AccountLink {
            plugin_id: plugin.clone(),
            account_id: AccountId::new("echo"),
        })
        .await
        .unwrap();
    assert_eq!(accepted, CommandOutcome::Accepted);
    assert_eq!(wait_linked(&host).await, AccountState::Linked);

    let lent = host.tokens(&plugin).await;
    assert_eq!(lent.len(), 1);
    assert_eq!(lent[0].account_id.as_str(), "echo");
    assert_eq!(lent[0].token.as_deref(), Some(SHORT));

    let unlinked = host
        .try_handle(Command::AccountUnlink {
            plugin_id: plugin.clone(),
            account_id: AccountId::new("echo"),
        })
        .await
        .unwrap();
    assert_eq!(unlinked, CommandOutcome::Accepted);
    assert_eq!(
        host.tokens(&plugin).await,
        [] as [jarvis_protocol::AccountToken; 0]
    );
    assert_eq!(accounts.0.lock().forgets, 1);
    let CommandOutcome::Accounts { accounts: listed } =
        host.try_handle(Command::AccountList).await.unwrap()
    else {
        panic!("not an account list");
    };
    assert_eq!(listed[0].state, AccountState::Unlinked);
}

#[tokio::test]
async fn a_plugin_outside_the_team_cannot_declare_an_account() {
    let accounts = Arc::new(FakeAccounts(Mutex::new(Script2::default())));
    let host = host(&accounts);
    let plugin = PluginId::new("jarvis.echo");
    host.register_plugin_accounts(&plugin, false, vec![decl(&["read"])]);

    let CommandOutcome::Accounts { accounts: listed } =
        host.try_handle(Command::AccountList).await.unwrap()
    else {
        panic!("not an account list");
    };
    assert_eq!(listed, [] as [jarvis_protocol::AccountInfo; 0]);
    let linked = host
        .try_handle(Command::AccountLink {
            plugin_id: plugin,
            account_id: AccountId::new("echo"),
        })
        .await
        .unwrap();
    assert!(matches!(
        linked,
        CommandOutcome::Rejected {
            error: jarvis_protocol::CommandError::UnknownAccount { .. }
        }
    ));
}

#[tokio::test]
async fn a_grant_narrower_than_the_manifest_lends_nothing_until_linked_again() {
    let accounts = Arc::new(FakeAccounts(Mutex::new(Script2 {
        narrow: true,
        ..Script2::default()
    })));
    let host = host(&accounts);
    let plugin = PluginId::new("jarvis.echo");
    host.register_plugin_accounts(&plugin, true, vec![decl(&["read", "write"])]);

    host.link_account(&plugin, &AccountId::new("echo")).unwrap();
    let state = wait_linked(&host).await;
    assert_eq!(state, AccountState::Unlinked);
    assert_eq!(
        host.tokens(&plugin).await,
        [] as [jarvis_protocol::AccountToken; 0],
        "a narrower grant must lend nothing"
    );

    accounts.0.lock().narrow = false;
    host.link_account(&plugin, &AccountId::new("echo")).unwrap();
    assert_eq!(wait_linked(&host).await, AccountState::Linked);
    assert_eq!(host.tokens(&plugin).await.len(), 1);
}

#[tokio::test]
async fn unlinking_cancels_a_sign_in_under_way_and_a_vault_failure_keeps_the_token_blocked() {
    let hold = Arc::new(Notify::new());
    let accounts = Arc::new(FakeAccounts(Mutex::new(Script2 {
        hold: Some(Arc::clone(&hold)),
        fail_forget: true,
        ..Script2::default()
    })));
    let host = host(&accounts);
    let plugin = PluginId::new("jarvis.echo");
    host.register_plugin_accounts(&plugin, true, vec![decl(&["read"])]);

    host.link_account(&plugin, &AccountId::new("echo")).unwrap();
    let unlinked = host
        .unlink_account(&plugin, &AccountId::new("echo"))
        .await
        .unwrap_err();
    assert!(matches!(
        unlinked,
        jarvis_protocol::CommandError::AccountFailed {
            failure: ConnectionFailure::VaultUnavailable
        }
    ));
    assert_eq!(
        host.tokens(&plugin).await,
        [] as [jarvis_protocol::AccountToken; 0]
    );
}

#[tokio::test]
async fn a_failed_sign_in_after_a_failed_unlink_keeps_the_token_blocked() {
    let accounts = Arc::new(FakeAccounts(Mutex::new(Script2 {
        fail_forget: true,
        ..Script2::default()
    })));
    let host = host(&accounts);
    let plugin = PluginId::new("jarvis.echo");
    let account = AccountId::new("echo");
    host.register_plugin_accounts(&plugin, true, vec![decl(&["read"])]);

    host.link_account(&plugin, &account).unwrap();
    assert_eq!(wait_linked(&host).await, AccountState::Linked);
    let unlinked = host.unlink_account(&plugin, &account).await.unwrap_err();
    assert!(matches!(
        unlinked,
        jarvis_protocol::CommandError::AccountFailed {
            failure: ConnectionFailure::VaultUnavailable
        }
    ));

    accounts.0.lock().refuse = true;
    host.link_account(&plugin, &account).unwrap();
    assert!(matches!(
        wait_linked(&host).await,
        AccountState::Failed {
            failure: ConnectionFailure::AuthorizationRefused
        }
    ));
    assert_eq!(
        host.tokens(&plugin).await,
        [] as [jarvis_protocol::AccountToken; 0],
        "a sign-in that fails after a failed unlink must not lend the old token"
    );

    accounts.0.lock().refuse = false;
    host.link_account(&plugin, &account).unwrap();
    assert_eq!(wait_linked(&host).await, AccountState::Linked);
    assert_eq!(host.tokens(&plugin).await.len(), 1);
}

#[tokio::test]
async fn a_sign_in_finishing_during_a_failed_unlink_keeps_the_token_blocked() {
    let hold = Arc::new(Notify::new());
    let accounts = Arc::new(FakeAccounts(Mutex::new(Script2 {
        hold: Some(Arc::clone(&hold)),
        on_cancel: OnCancel::Ignore,
        fail_forget: true,
        ..Script2::default()
    })));
    let host = host(&accounts);
    let plugin = PluginId::new("jarvis.echo");
    let account = AccountId::new("echo");
    host.register_plugin_accounts(&plugin, true, vec![decl(&["read"])]);

    host.link_account(&plugin, &account).unwrap();
    let release = async {
        tokio::task::yield_now().await;
        hold.notify_one();
    };
    let (unlinked, ()) = tokio::join!(host.unlink_account(&plugin, &account), release);
    assert!(matches!(
        unlinked,
        Err(jarvis_protocol::CommandError::AccountFailed {
            failure: ConnectionFailure::VaultUnavailable
        })
    ));
    let CommandOutcome::Accounts { accounts: listed } =
        host.try_handle(Command::AccountList).await.unwrap()
    else {
        panic!("not an account list");
    };
    assert_eq!(
        listed[0].state,
        AccountState::Failed {
            failure: ConnectionFailure::VaultUnavailable
        }
    );
    assert_eq!(
        host.tokens(&plugin).await,
        [] as [jarvis_protocol::AccountToken; 0],
        "a sign-in finishing during a failed unlink must not unblock the token"
    );
}

#[tokio::test]
async fn a_stale_list_does_not_overwrite_a_sign_in_under_way() {
    let linked_entered = Arc::new(Notify::new());
    let linked_hold = Arc::new(Notify::new());
    let auth_hold = Arc::new(Notify::new());
    let accounts = Arc::new(FakeAccounts(Mutex::new(Script2 {
        linked_entered: Some(Arc::clone(&linked_entered)),
        linked_hold: Some(Arc::clone(&linked_hold)),
        hold: Some(Arc::clone(&auth_hold)),
        ..Script2::default()
    })));
    let host = host(&accounts);
    let plugin = PluginId::new("jarvis.echo");
    let account = AccountId::new("echo");
    host.register_plugin_accounts(&plugin, true, vec![decl(&["read"])]);

    let listing = {
        let host = host.clone();
        tokio::spawn(async move { host.list_accounts().await })
    };
    linked_entered.notified().await;
    host.link_account(&plugin, &account).unwrap();
    linked_hold.notify_one();
    let listed = listing.await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(
        host.inner.accounts.lock()[0].state,
        AccountState::Authorizing
    );
    auth_hold.notify_one();
    assert_eq!(wait_linked(&host).await, AccountState::Linked);
}

#[tokio::test]
async fn a_linked_account_whose_token_cannot_be_had_is_still_named() {
    let accounts = Arc::new(FakeAccounts(Mutex::new(Script2::default())));
    let host = host(&accounts);
    let plugin = PluginId::new("jarvis.echo");
    host.register_plugin_accounts(&plugin, true, vec![decl(&["read"])]);
    host.link_account(&plugin, &AccountId::new("echo")).unwrap();
    assert_eq!(wait_linked(&host).await, AccountState::Linked);

    accounts.0.lock().fail_token = true;
    assert_eq!(
        host.tokens(&plugin).await,
        [jarvis_protocol::AccountToken {
            account_id: AccountId::new("echo"),
            token: None,
        }]
    );
}
