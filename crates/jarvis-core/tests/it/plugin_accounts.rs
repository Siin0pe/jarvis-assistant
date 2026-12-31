//! A plugin host gives each of a plugin's MCP servers the port that lends
//! its linked accounts' short tokens.

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{AccountToken, PluginAccounts, PluginId, PluginState, PluginTokens};

use crate::support::mcp::{FakeLauncher, FakePluginStore};
use crate::support::plugin_host::{self, plugin};

struct NoAccounts;

#[async_trait]
impl PluginAccounts for NoAccounts {
    async fn tokens(&self, _plugin_id: &PluginId) -> Vec<AccountToken> {
        Vec::new()
    }
}

#[tokio::test]
async fn a_plugin_server_is_given_the_accounts_port() {
    let launcher = FakeLauncher::with(&[("echo", &["echo.say"])]);
    let plugins = vec![plugin("jarvis.echo", "echo", true, Vec::new())];
    let plugin_host::Setup {
        host,
        events: mut receiver,
        ..
    } = plugin_host::setup(Arc::clone(&launcher), plugins, FakePluginStore::default());
    let host = host.with_accounts(PluginTokens::new(Arc::new(NoAccounts)));
    host.start();
    assert_eq!(
        plugin_host::state_of(&mut receiver, "jarvis.echo").await,
        PluginState::Starting
    );
    assert_eq!(
        plugin_host::state_of(&mut receiver, "jarvis.echo").await,
        PluginState::Running
    );
    assert!(launcher.accounts().is_some());
}
