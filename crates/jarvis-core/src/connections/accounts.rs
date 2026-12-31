//! The accounts a team plugin declares (`[[accounts]]`, primitive Compte):
//! linked and unlinked from Connexions, their state published as
//! `account.state`, and the short tokens lent to the plugin's server at each
//! call. The long token stays in the vault of `AccountConnector`; this host
//! holds the guard (team plugin, manifest scopes) and the states.

use async_trait::async_trait;
use jarvis_protocol::{
    AccountDecl, AccountId, AccountInfo, AccountState, AccountToken, CommandError,
    ConnectionFailure, Event, PluginAccounts, PluginId,
};
use tokio_util::sync::CancellationToken;

use super::ConnectionHost;
use super::run;
use super::state::{AccountEntry, Inner};

impl Inner {
    /// Sets `state` of one account and publishes it when it changed.
    pub(super) fn set_account_state(
        &self,
        plugin_id: &PluginId,
        account_id: &AccountId,
        state: AccountState,
    ) {
        let changed = {
            let mut accounts = self.accounts.lock();
            let Some(entry) = accounts
                .iter_mut()
                .find(|entry| &entry.plugin_id == plugin_id && &entry.decl.id == account_id)
            else {
                return;
            };
            if entry.state == state {
                false
            } else {
                entry.state = state.clone();
                true
            }
        };
        if changed {
            self.publish_account_state(plugin_id, account_id, state);
        }
    }

    /// Updates `state` from a list read only when the account was left as the
    /// snapshot saw it and no sign-in or unlink is under way, so a stale
    /// answer never overwrites a state change; gives the state kept.
    pub(super) fn refresh_account_state(
        &self,
        plugin_id: &PluginId,
        account_id: &AccountId,
        seen: &AccountState,
        state: AccountState,
    ) -> AccountState {
        let (changed, answer) = {
            let mut accounts = self.accounts.lock();
            let Some(entry) = accounts
                .iter_mut()
                .find(|entry| &entry.plugin_id == plugin_id && &entry.decl.id == account_id)
            else {
                return state;
            };
            if entry.unlinking
                || &entry.state != seen
                || entry.run.is_some()
                || entry.state == state
            {
                (false, entry.state.clone())
            } else {
                entry.state = state.clone();
                (true, state)
            }
        };
        if changed {
            self.publish_account_state(plugin_id, account_id, answer.clone());
        }
        answer
    }

    /// Ends the sign-in that succeeded: lifts the block a failed unlink left,
    /// sets the account `linked` and publishes it when the state changed.
    /// An unlink under way keeps the block and decides the final state.
    pub(super) fn mark_account_linked(&self, plugin_id: &PluginId, account_id: &AccountId) {
        let changed = {
            let mut accounts = self.accounts.lock();
            let Some(entry) = accounts
                .iter_mut()
                .find(|entry| &entry.plugin_id == plugin_id && &entry.decl.id == account_id)
            else {
                return;
            };
            entry.run = None;
            if entry.unlinking {
                return;
            }
            entry.blocked = false;
            if entry.state == AccountState::Linked {
                false
            } else {
                entry.state = AccountState::Linked;
                true
            }
        };
        if changed {
            self.publish_account_state(plugin_id, account_id, AccountState::Linked);
        }
    }

    /// Ends the sign-in that failed, unless an unlink is deciding the state.
    pub(super) fn fail_account_run(
        &self,
        plugin_id: &PluginId,
        account_id: &AccountId,
        failure: ConnectionFailure,
    ) {
        let changed = {
            let mut accounts = self.accounts.lock();
            let Some(entry) = accounts
                .iter_mut()
                .find(|entry| &entry.plugin_id == plugin_id && &entry.decl.id == account_id)
            else {
                return;
            };
            entry.run = None;
            if entry.unlinking {
                return;
            }
            let state = AccountState::Failed { failure };
            if entry.state == state {
                false
            } else {
                entry.state = state;
                true
            }
        };
        if changed {
            self.publish_account_state(plugin_id, account_id, AccountState::Failed { failure });
        }
    }

    fn publish_account_state(
        &self,
        plugin_id: &PluginId,
        account_id: &AccountId,
        state: AccountState,
    ) {
        self.bus.publish(
            None,
            Event::AccountState {
                plugin_id: plugin_id.clone(),
                account_id: account_id.clone(),
                state,
            },
        );
    }
}

impl ConnectionHost {
    /// Records the accounts a plugin declares. Only a plugin of the team
    /// (ADR-0138) may declare one; another plugin's accounts are ignored.
    pub fn register_plugin_accounts(
        &self,
        plugin_id: &PluginId,
        team: bool,
        accounts: Vec<AccountDecl>,
    ) {
        if accounts.is_empty() {
            return;
        }
        if !team {
            tracing::warn!(plugin_id = %plugin_id, "a plugin outside the team declares accounts: ignored");
            return;
        }
        let mut entries = self.inner.accounts.lock();
        for account in accounts {
            if entries
                .iter()
                .any(|entry| &entry.plugin_id == plugin_id && entry.decl.id == account.id)
            {
                continue;
            }
            entries.push(AccountEntry::new(plugin_id.clone(), account));
        }
    }

    /// Every account the plugins declare, with where it stands
    /// (`account.list`).
    pub async fn list_accounts(&self) -> Vec<AccountInfo> {
        let connector = self.inner.account_connector.get().cloned();
        let snapshot: Vec<(PluginId, AccountDecl, AccountState)> = {
            let entries = self.inner.accounts.lock();
            let mut snapshot = Vec::with_capacity(entries.len());
            for entry in entries.iter() {
                snapshot.push((
                    entry.plugin_id.clone(),
                    entry.decl.clone(),
                    entry.state.clone(),
                ));
            }
            snapshot
        };
        let mut accounts = Vec::with_capacity(snapshot.len());
        for (plugin_id, decl, seen) in snapshot {
            let state = match (&connector, &seen) {
                (Some(connector), AccountState::Unlinked | AccountState::Linked) => {
                    match connector.linked(&plugin_id, &decl).await {
                        Ok(true) => AccountState::Linked,
                        Ok(false) => AccountState::Unlinked,
                        Err(err) => {
                            run::log_failure(&err, "account status");
                            seen.clone()
                        }
                    }
                }
                _ => seen.clone(),
            };
            let state = self
                .inner
                .refresh_account_state(&plugin_id, &decl.id, &seen, state);
            accounts.push(AccountInfo {
                plugin_id,
                account_id: decl.id,
                name: decl.name,
                scopes: decl.scopes,
                state,
            });
        }
        accounts
    }

    /// Starts the sign-in to `account_id` of `plugin_id` (`account.link`);
    /// `account.state` follows. An account already authorizing or linked is
    /// left as it is.
    ///
    /// # Errors
    ///
    /// [`CommandError::UnknownAccount`] when no team plugin declares it;
    /// [`CommandError::Unavailable`] when this build has no account
    /// connector.
    pub fn link_account(
        &self,
        plugin_id: &PluginId,
        account_id: &AccountId,
    ) -> Result<(), CommandError> {
        let Some(connector) = self.inner.account_connector.get().cloned() else {
            return Err(CommandError::Unavailable {
                command: "account.link".to_owned(),
            });
        };
        let lang = self.inner.bus.language();
        let mut accounts = self.inner.accounts.lock();
        let entry = accounts
            .iter_mut()
            .find(|entry| &entry.plugin_id == plugin_id && &entry.decl.id == account_id)
            .ok_or_else(|| unknown(plugin_id, account_id))?;
        if matches!(
            entry.state,
            AccountState::Authorizing | AccountState::Linked
        ) || entry.unlinking
        {
            return Ok(());
        }
        let cancel = CancellationToken::new();
        let decl = entry.decl.clone();
        let host = self.clone();
        let plugin = plugin_id.clone();
        let account = account_id.clone();
        let task_cancel = cancel.clone();
        // Published and kept under the same lock as the run, so an unlink
        // cannot miss the sign-in it must cancel.
        self.inner
            .publish_account_state(plugin_id, account_id, AccountState::Authorizing);
        entry.state = AccountState::Authorizing;
        let task = tokio::spawn(async move {
            match connector
                .authorize(&plugin, &decl, lang, &task_cancel)
                .await
            {
                Ok(()) => host.inner.mark_account_linked(&plugin, &account),
                Err(err) => {
                    run::log_failure(&err, "account authorize");
                    let failure = failure_of(&err);
                    host.inner.fail_account_run(&plugin, &account, failure);
                }
            }
        });
        entry.run = Some((cancel, task));
        Ok(())
    }

    /// Signs out of `account_id` of `plugin_id` and stops lending its token
    /// at once (`account.unlink`); `account.state` follows with `unlinked`.
    ///
    /// # Errors
    ///
    /// [`CommandError::UnknownAccount`] when no team plugin declares it;
    /// [`CommandError::Unavailable`] when this build has no account
    /// connector; [`CommandError::AccountFailed`] when the vault refuses to
    /// forget the long token.
    pub async fn unlink_account(
        &self,
        plugin_id: &PluginId,
        account_id: &AccountId,
    ) -> Result<(), CommandError> {
        let Some(connector) = self.inner.account_connector.get().cloned() else {
            return Err(CommandError::Unavailable {
                command: "account.unlink".to_owned(),
            });
        };
        let run = {
            let mut accounts = self.inner.accounts.lock();
            let entry = accounts
                .iter_mut()
                .find(|entry| &entry.plugin_id == plugin_id && &entry.decl.id == account_id)
                .ok_or_else(|| unknown(plugin_id, account_id))?;
            entry.blocked = true;
            entry.unlinking = true;
            entry.run.take()
        };
        if let Some((cancel, task)) = run {
            cancel.cancel();
            if let Err(err) = task.await
                && err.is_panic()
            {
                tracing::error!(plugin_id = %plugin_id, "the account sign-in task panicked");
            }
        }
        match connector.forget(plugin_id, account_id).await {
            Ok(()) => {
                self.inner
                    .set_account_state(plugin_id, account_id, AccountState::Unlinked);
                let mut accounts = self.inner.accounts.lock();
                if let Some(entry) = accounts
                    .iter_mut()
                    .find(|entry| &entry.plugin_id == plugin_id && &entry.decl.id == account_id)
                {
                    entry.blocked = false;
                    entry.unlinking = false;
                }
                Ok(())
            }
            Err(err) => {
                run::log_failure(&err, "account forget");
                let failure = failure_of(&err);
                self.inner.set_account_state(
                    plugin_id,
                    account_id,
                    AccountState::Failed { failure },
                );
                let mut accounts = self.inner.accounts.lock();
                if let Some(entry) = accounts
                    .iter_mut()
                    .find(|entry| &entry.plugin_id == plugin_id && &entry.decl.id == account_id)
                {
                    entry.unlinking = false;
                }
                Err(CommandError::AccountFailed { failure })
            }
        }
    }
}

fn unknown(plugin_id: &PluginId, account_id: &AccountId) -> CommandError {
    CommandError::UnknownAccount {
        plugin_id: plugin_id.clone(),
        account_id: account_id.clone(),
    }
}

fn failure_of(err: &jarvis_protocol::ConnectError) -> ConnectionFailure {
    match err {
        jarvis_protocol::ConnectError::AuthorizationRequired => {
            ConnectionFailure::AuthorizationRefused
        }
        jarvis_protocol::ConnectError::Failed { failure, .. } => *failure,
    }
}

#[async_trait]
impl PluginAccounts for ConnectionHost {
    async fn tokens(&self, plugin_id: &PluginId) -> Vec<AccountToken> {
        let Some(connector) = self.inner.account_connector.get().cloned() else {
            return Vec::new();
        };
        let entries: Vec<AccountDecl> = {
            let accounts = self.inner.accounts.lock();
            let mut entries = Vec::new();
            for entry in accounts.iter() {
                if &entry.plugin_id == plugin_id && !entry.blocked {
                    entries.push(entry.decl.clone());
                }
            }
            entries
        };
        let mut tokens = Vec::new();
        for decl in entries {
            match connector.token(plugin_id, &decl).await {
                Ok(Some(token)) => tokens.push(token),
                Ok(None) => {}
                // Left out, the account would look unlinked, and a server
                // with a second account would act from that one instead.
                Err(err) => {
                    run::log_failure(&err, "account token");
                    tokens.push(AccountToken {
                        account_id: decl.id,
                        token: None,
                    });
                }
            }
        }
        tokens
    }
}
