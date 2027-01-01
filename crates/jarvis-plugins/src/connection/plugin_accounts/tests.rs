use super::*;

#[test]
fn a_plugin_account_key_is_under_plugin_and_not_mcp() {
    let key = key(&PluginId::new("jarvis.echo"), &AccountId::new("echo"));
    assert_eq!(key.as_str(), "plugin:jarvis.echo:echo");
}

#[test]
fn a_grant_covers_only_the_scopes_it_was_given() {
    let granted = vec!["read".to_owned(), "write".to_owned()];
    assert!(covers(&granted, &["read".to_owned()]));
    assert!(!covers(&granted, &["read".to_owned(), "delete".to_owned()]));
}

#[test]
fn a_token_answer_that_names_fewer_scopes_is_not_honoured() {
    let asked = vec!["read".to_owned(), "write".to_owned()];
    let named: oauth2::basic::BasicTokenResponse = serde_json::from_value(serde_json::json!({
        "access_token": "short-secret",
        "token_type": "Bearer",
        "expires_in": 30,
        "refresh_token": "long-secret",
        "scope": "read"
    }))
    .unwrap();
    let tokens = Tokens::from(named);
    assert_eq!(tokens.granted, Some(vec!["read".to_owned()]));
    assert!(!honoured(&tokens, &asked, true));

    let silent: oauth2::basic::BasicTokenResponse = serde_json::from_value(serde_json::json!({
        "access_token": "short-secret",
        "token_type": "Bearer",
        "expires_in": 30,
        "refresh_token": "long-secret"
    }))
    .unwrap();
    assert!(honoured(&Tokens::from(silent), &asked, true));
}

#[test]
fn a_refresh_token_honours_offline_access() {
    let asked = vec!["offline_access".to_owned(), "read".to_owned()];
    let mut tokens = Tokens {
        access: "short-secret".to_owned(),
        refresh: Some("long-secret".to_owned()),
        lasts: Some(Duration::from_secs(30)),
        granted: Some(vec!["read".to_owned()]),
    };
    assert!(honoured(&tokens, &asked, tokens.refresh.is_some()));
    tokens.refresh = None;
    // Initial sign-in without a long token does not honour `offline_access`.
    assert!(!honoured(&tokens, &asked, tokens.refresh.is_some()));
    // A refresh that keeps the existing long token still honours it.
    assert!(honoured(&tokens, &asked, true));
    tokens.granted = Some(Vec::new());
    assert!(!honoured(&tokens, &asked, true));
}

#[test]
fn a_short_token_and_its_storage_hide_the_token() {
    let tokens = Tokens {
        access: "short-secret".to_owned(),
        refresh: Some("long-secret".to_owned()),
        lasts: Some(Duration::from_secs(30)),
        granted: None,
    };
    let cached = CachedToken {
        access: tokens.access.clone(),
        until: Instant::now(),
        scopes: vec!["read".to_owned()],
    };
    assert!(!format!("{cached:?}").contains("short-secret"));
    let token = AccountToken {
        account_id: AccountId::new("echo"),
        token: Some(tokens.access),
    };
    assert!(!format!("{token:?}").contains("short-secret"));
}

#[test]
fn a_long_refresh_token_is_kept_in_pieces() {
    let long = "a".repeat(CONNECTION_ENV_VALUE_MAX_CHARS * 2 + 1);
    assert_eq!(pieces(&long).count(), 3);
}

#[test]
fn a_token_that_lasts_absurdly_long_is_not_added_to_the_clock() {
    let connector = HttpConnector::new(
        Arc::new(Vault::default()) as Arc<dyn ConnectionVault>,
        Arc::new(NoBrowser),
    );
    let key = key(&PluginId::new("jarvis.echo"), &AccountId::new("echo"));
    let tokens = Tokens {
        access: "short-secret".to_owned(),
        refresh: None,
        lasts: Some(Duration::MAX),
        granted: None,
    };
    assert_eq!(
        remember(&connector, &key, &tokens, &["read".to_owned()]),
        "short-secret"
    );
    let cached = connector.account_tokens.lock();
    let entry = cached.get(&key).unwrap();
    assert!(entry.until <= Instant::now());
}

#[derive(Default)]
struct Vault(parking_lot::Mutex<std::collections::HashMap<ConnectionSecret, String>>);

impl ConnectionVault for Vault {
    fn load(
        &self,
        _id: &ConnectionId,
        secret: &ConnectionSecret,
    ) -> Result<Option<String>, StoreError> {
        Ok(self.0.lock().get(secret).cloned())
    }

    fn save(
        &self,
        _id: &ConnectionId,
        secret: &ConnectionSecret,
        value: &str,
    ) -> Result<(), StoreError> {
        self.0.lock().insert(secret.clone(), value.to_owned());
        Ok(())
    }

    fn clear(&self, _id: &ConnectionId, secret: &ConnectionSecret) -> Result<(), StoreError> {
        self.0.lock().remove(secret);
        Ok(())
    }
}

struct NoBrowser;

impl super::super::Browser for NoBrowser {
    fn open(&self, _url: &str) -> Result<(), String> {
        Ok(())
    }
}

struct CapturingBrowser(Arc<parking_lot::Mutex<Option<String>>>);

impl super::super::Browser for CapturingBrowser {
    fn open(&self, url: &str) -> Result<(), String> {
        *self.0.lock() = Some(url.to_owned());
        Ok(())
    }
}

async fn guard() -> OwnedMutexGuard<()> {
    Arc::new(tokio::sync::Mutex::new(())).lock_owned().await
}

#[tokio::test]
async fn a_cancelled_vault_write_holds_the_lock_until_it_ends() {
    let entered = Arc::new(tokio::sync::Notify::new());
    let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
    let vault: Arc<dyn ConnectionVault> = Arc::new(Vault::default());
    let gate = Arc::new(tokio::sync::Mutex::new(()));
    let held = Arc::clone(&gate).lock_owned().await;
    let notify = Arc::clone(&entered);
    let task = tokio::spawn(on_vault(vault, held, move |_| {
        notify.notify_one();
        go_rx.recv().unwrap();
        Ok::<(), ConnectError>(())
    }));
    entered.notified().await;
    task.abort();
    tokio::task::yield_now().await;
    assert!(
        Arc::clone(&gate).try_lock_owned().is_err(),
        "the lock is still held while the vault work runs"
    );
    go_tx.send(()).unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    loop {
        if Arc::clone(&gate).try_lock_owned().is_ok() {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the lock was never released"
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

fn decl(scopes: &[&str]) -> AccountDecl {
    AccountDecl {
        id: AccountId::new("echo"),
        authorization_parameters: std::collections::BTreeMap::new(),
        name: jarvis_protocol::Localized::en_fr("Echo account", "Compte Écho"),
        summary: None,
        authorization_url: jarvis_protocol::ConnectionUrl::parse(
            "https://accounts.example/authorize",
        )
        .unwrap(),
        token_url: jarvis_protocol::ConnectionUrl::parse("https://accounts.example/token").unwrap(),
        client_id: "jarvis-echo".to_owned(),
        scopes: scopes.iter().map(|&scope| scope.to_owned()).collect(),
    }
}

#[tokio::test]
async fn a_plugin_account_signs_in_on_localhost() {
    let opened = Arc::new(parking_lot::Mutex::new(None));
    let connector = HttpConnector::new(
        Arc::new(Vault::default()) as Arc<dyn ConnectionVault>,
        Arc::new(CapturingBrowser(Arc::clone(&opened))),
    );
    let account = AccountDecl {
        id: AccountId::new("outlook"),
        authorization_parameters: std::collections::BTreeMap::new(),
        name: jarvis_protocol::Localized::en_fr("Outlook", "Outlook"),
        summary: None,
        authorization_url: jarvis_protocol::ConnectionUrl::parse(
            "https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize",
        )
        .unwrap(),
        token_url: jarvis_protocol::ConnectionUrl::parse(
            "https://login.microsoftonline.com/consumers/oauth2/v2.0/token",
        )
        .unwrap(),
        client_id: "app-id".to_owned(),
        scopes: vec!["offline_access".to_owned(), "User.Read".to_owned()],
    };
    let cancel = CancellationToken::new();
    cancel.cancel();
    let refused = connector
        .authorize(
            &PluginId::new("jarvis.outlook"),
            &account,
            Lang::Fr,
            &cancel,
        )
        .await;
    assert!(refused.is_err(), "a cancelled sign-in is refused");
    let page = opened.lock().clone().expect("the sign-in page opened");
    let page = reqwest::Url::parse(&page).unwrap();
    let redirect = page
        .query_pairs()
        .find(|(key, _)| key == "redirect_uri")
        .map(|(_, value)| value.into_owned())
        .expect("a redirect_uri");
    assert!(redirect.starts_with("http://localhost:"), "{redirect}");
    assert!(redirect.ends_with("/callback"), "{redirect}");
}

#[test]
fn only_an_organization_account_needs_an_administrator() {
    let failure = |tenant: &str, err: CallbackError| {
        let mut account = decl(&["User.Read"]);
        account.authorization_url = jarvis_protocol::ConnectionUrl::parse(&format!(
            "https://login.microsoftonline.com/{tenant}/oauth2/v2.0/authorize"
        ))
        .unwrap();
        match sign_in_failed(&account, err) {
            ConnectError::Failed { failure, .. } => Some(failure),
            ConnectError::AuthorizationRequired => None,
        }
    };
    assert_eq!(
        failure("organizations", CallbackError::ConsentMissing),
        Some(ConnectionFailure::AdminApprovalNeeded)
    );
    assert_eq!(
        failure("consumers", CallbackError::ConsentMissing),
        Some(ConnectionFailure::AuthorizationRefused)
    );
    assert_eq!(
        failure(
            "organizations",
            CallbackError::Refused("access_denied".to_owned())
        ),
        Some(ConnectionFailure::AuthorizationRefused)
    );
}

#[tokio::test]
async fn a_linked_account_lends_only_its_short_token_and_unlink_clears_it() {
    let vault = Arc::new(Vault::default());
    let plugin = PluginId::new("jarvis.echo");
    let key = key(&plugin, &AccountId::new("echo"));
    let long = "long-refresh-token";
    let short = "short-access-token";
    save_grant(
        Arc::clone(&vault) as Arc<dyn ConnectionVault>,
        key.clone(),
        long.to_owned(),
        vec!["read".to_owned()],
        guard().await,
    )
    .await
    .unwrap();
    let connector = HttpConnector::new(
        Arc::clone(&vault) as Arc<dyn ConnectionVault>,
        Arc::new(NoBrowser),
    );
    connector.account_tokens.lock().insert(
        key,
        CachedToken {
            access: short.to_owned(),
            until: Instant::now() + Duration::from_secs(60),
            scopes: vec!["read".to_owned()],
        },
    );
    let account = decl(&["read"]);
    let lent = connector.token(&plugin, &account).await.unwrap().unwrap();
    assert_eq!(lent.token.as_deref(), Some(short));
    assert_ne!(lent.token.as_deref(), Some(long));
    assert!(!format!("{lent:?}").contains(short));

    connector
        .forget(&plugin, &AccountId::new("echo"))
        .await
        .unwrap();
    assert!(connector.token(&plugin, &account).await.unwrap().is_none());
    assert!(vault.0.lock().is_empty());
}

#[tokio::test]
async fn a_grant_is_kept_in_the_vault_as_pieces_and_cleared_whole() {
    let vault = Arc::new(Vault::default());
    let key = key(&PluginId::new("jarvis.echo"), &AccountId::new("echo"));
    let long = "r".repeat(CONNECTION_ENV_VALUE_MAX_CHARS + 4);
    save_grant(
        Arc::clone(&vault) as Arc<dyn ConnectionVault>,
        key.clone(),
        long.clone(),
        vec!["read".to_owned()],
        guard().await,
    )
    .await
    .unwrap();
    let loaded = load_grant(
        Arc::clone(&vault) as Arc<dyn ConnectionVault>,
        key.clone(),
        guard().await,
    )
    .await
    .unwrap()
    .1
    .unwrap();
    assert_eq!(loaded.0, long);
    assert_eq!(loaded.1, ["read"]);
    assert!(vault.0.lock().len() > 1, "the long token is cut in pieces");

    clear_grant(
        Arc::clone(&vault) as Arc<dyn ConnectionVault>,
        key.clone(),
        guard().await,
    )
    .await
    .unwrap();
    assert!(
        load_grant(
            Arc::clone(&vault) as Arc<dyn ConnectionVault>,
            key,
            guard().await,
        )
        .await
        .unwrap()
        .1
        .is_none()
    );
    assert!(vault.0.lock().is_empty());
}

#[tokio::test]
async fn a_linked_account_whose_refresh_fails_is_still_named() {
    let vault = Arc::new(Vault::default());
    let plugin = PluginId::new("jarvis.echo");
    save_grant(
        Arc::clone(&vault) as Arc<dyn ConnectionVault>,
        key(&plugin, &AccountId::new("echo")),
        "long-refresh-token".to_owned(),
        vec!["read".to_owned()],
        guard().await,
    )
    .await
    .unwrap();
    let connector = HttpConnector::new(
        Arc::clone(&vault) as Arc<dyn ConnectionVault>,
        Arc::new(NoBrowser),
    );
    // `.example` never resolves: the token endpoint cannot be reached.
    let lent = connector
        .token(&plugin, &decl(&["read"]))
        .await
        .unwrap()
        .expect("a linked account is named");
    assert_eq!(lent.token, None);
}
