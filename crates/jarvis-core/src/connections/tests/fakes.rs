//! The fakes of the connections' tests: a server, a connector, an engine
//! and a store in memory.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

use async_trait::async_trait;
use jarvis_protocol::{
    AccountAddress, AttachedServer, CallCard, CallRefusal, ClientRegistration, ConnectError,
    ConnectionArgument, ConnectionAuthorization, ConnectionCommand, ConnectionConsent,
    ConnectionFailure, ConnectionMetadata, ConnectionSecret, ConnectionVault, EngineError, Lang,
    McpSession, PermissionSettings, PermissionStore, PluginId, ProcessExit, StoreError, ToolCall,
    ToolResult, ToolSpec, TurnId,
};
use parking_lot::Mutex;

use super::super::*;
use crate::permissions::{PathLookup, PathResolver};

/// A server with one tool, stopped on demand.
pub(super) struct FakeSession {
    pub(super) tools: Vec<ToolSpec>,
    pub(super) account: Option<AccountAddress>,
    pub(super) gone: CancellationToken,
}

#[async_trait]
impl McpSession for FakeSession {
    fn tools(&self) -> &[ToolSpec] {
        &self.tools
    }

    fn account(&self) -> Option<&AccountAddress> {
        self.account.as_ref()
    }

    fn refusal(&self, _call: &ToolCall) -> Option<CallRefusal> {
        None
    }

    fn card(&self, _call: &ToolCall, _object: Option<&str>, _lang: Lang) -> Option<CallCard> {
        None
    }

    async fn call(
        &self,
        _turn: &TurnId,
        _lang: Lang,
        call: &ToolCall,
        _cancel: CancellationToken,
    ) -> ToolResult {
        crate::agent::error_result(&call.id, "not called in these tests".to_owned())
    }

    async fn stopped(&self) -> ProcessExit {
        self.gone.cancelled().await;
        ProcessExit {
            status: "the connection closed".to_owned(),
            last_error_line: None,
        }
    }

    async fn stop(&self) {
        self.gone.cancel();
    }
}

/// What the fake connector does and saw.
#[derive(Default)]
pub(super) struct Script {
    /// Tokens kept, by connection: a server that asks for a sign-in
    /// connects only with them.
    pub(super) signed_in: Vec<ConnectionId>,
    pub(super) asks_sign_in: bool,
    pub(super) refuses_sign_in: bool,
    /// Holds a sign-in open until it is notified.
    pub(super) hold_sign_in: Option<Arc<Notify>>,
    pub(super) unreachable: bool,
    /// The address its account has.
    pub(super) account: Option<AccountAddress>,
    /// The one server this build has no client for.
    pub(super) no_client_for: Option<ConnectionUrl>,
    pub(super) authorizations: usize,
    /// The language each authorization was given.
    pub(super) languages: Vec<Lang>,
    pub(super) forgotten: Vec<ConnectionId>,
    /// How many times a local connection was connected.
    pub(super) local_connects: usize,
    /// Holds the next connection open until it is notified.
    pub(super) hold_connect: Option<Arc<Notify>>,
    /// The last server given, to make it stop.
    pub(super) last: Option<CancellationToken>,
    /// The name of the one tool the server lists, else `agenda.today`.
    pub(super) tool: Option<&'static str>,
}

#[derive(Default)]
pub(super) struct FakeConnector(pub(super) Mutex<Script>);

#[async_trait]
impl McpConnector for FakeConnector {
    fn can_sign_in(&self, url: &ConnectionUrl) -> bool {
        self.0.lock().no_client_for.as_ref() != Some(url)
    }

    async fn inspect(&self, url: &ConnectionUrl) -> Result<ConnectionMetadata, ConnectError> {
        Ok(ConnectionMetadata {
            url: url.clone(),
            authorization: Some(ConnectionAuthorization {
                issuer: None,
                scopes: Vec::new(),
                registration: ClientRegistration::MetadataDocument,
            }),
        })
    }

    async fn connect(&self, connection: &Connection) -> Result<Box<dyn McpSession>, ConnectError> {
        let hold = {
            let mut script = self.0.lock();
            if connection.is_local() {
                script.local_connects += 1;
            }
            script.hold_connect.clone()
        };
        if let Some(hold) = hold {
            hold.notified().await;
        }
        let mut script = self.0.lock();
        if script.unreachable {
            return Err(ConnectError::Failed {
                failure: ConnectionFailure::Unreachable,
                detail: "refused".to_owned(),
            });
        }
        if script.asks_sign_in && !script.signed_in.contains(connection.id()) {
            return Err(ConnectError::AuthorizationRequired);
        }
        let gone = CancellationToken::new();
        script.last = Some(gone.clone());
        Ok(Box::new(FakeSession {
            tools: vec![ToolSpec {
                name: script.tool.unwrap_or("agenda.today").to_owned(),
                description: "Today's events".to_owned(),
                input_schema: serde_json::json!({ "type": "object" }),
            }],
            account: script.account.clone(),
            gone,
        }))
    }

    async fn authorize(&self, connection: &Connection, lang: Lang) -> Result<(), ConnectError> {
        let hold = {
            let mut script = self.0.lock();
            script.authorizations += 1;
            script.languages.push(lang);
            script.hold_sign_in.clone()
        };
        if let Some(hold) = hold {
            hold.notified().await;
        }
        let mut script = self.0.lock();
        if script.refuses_sign_in {
            return Err(ConnectError::Failed {
                failure: ConnectionFailure::AuthorizationRefused,
                detail: "access_denied".to_owned(),
            });
        }
        script.signed_in.push(connection.id().clone());
        Ok(())
    }

    async fn forget(&self, connection: &Connection) -> Result<(), ConnectError> {
        let mut script = self.0.lock();
        script.signed_in.retain(|id| id != connection.id());
        script.forgotten.push(connection.id().clone());
        Ok(())
    }
}

/// A server the fake engine holds: its owner, its session, its policies.
pub(super) type Attached = (
    PluginId,
    Arc<dyn McpSession>,
    Vec<jarvis_protocol::ToolPolicy>,
);

/// An engine that keeps the attached servers and their policies.
#[derive(Default)]
pub(super) struct FakeServers {
    pub(super) attached: Mutex<Vec<Attached>>,
}

#[async_trait]
impl ServerHost for FakeServers {
    async fn attach(&self, server: AttachedServer) -> Result<(), EngineError> {
        self.attached
            .lock()
            .push((server.owner, Arc::from(server.session), server.tools));
        Ok(())
    }

    async fn detach(&self, owner: &PluginId) {
        let removed: Vec<_> = {
            let mut attached = self.attached.lock();
            let (gone, kept) = attached.drain(..).partition(|(id, _, _)| id == owner);
            *attached = kept;
            gone
        };
        for (_, session, _) in removed {
            session.stop().await;
        }
    }

    async fn stopped(&self, owner: &PluginId) -> Option<ProcessExit> {
        let session = self
            .attached
            .lock()
            .iter()
            .find(|(id, _, _)| id == owner)
            .map(|(_, session, _)| Arc::clone(session))?;
        Some(session.stopped().await)
    }
}

/// Resolves every absolute path to itself.
#[derive(Debug)]
pub(super) struct Paths;

impl PathResolver for Paths {
    fn canonicalize(&self, path: &str, _lookup: PathLookup) -> std::io::Result<String> {
        Ok(path.to_owned())
    }

    fn holds_entries(&self, _path: &str) -> std::io::Result<bool> {
        Ok(false)
    }
}

/// Records what the permission gate saves.
#[derive(Default)]
pub(super) struct PermissionSaves(pub(super) Mutex<Vec<PermissionSettings>>);

impl PermissionStore for PermissionSaves {
    fn save(&self, settings: &PermissionSettings) -> Result<(), StoreError> {
        self.0.lock().push(settings.clone());
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct MemoryStore {
    pub(super) saved: Mutex<Vec<Connection>>,
    pub(super) refuses: AtomicBool,
}

impl MemoryStore {
    pub(super) fn refusing() -> Self {
        Self {
            refuses: AtomicBool::new(true),
            ..Self::default()
        }
    }
}

impl ConnectionStore for MemoryStore {
    fn connections(&self) -> Result<Vec<Connection>, StoreError> {
        Ok(self.saved.lock().clone())
    }

    fn save_connection(&self, connection: &Connection) -> Result<(), StoreError> {
        if self.refuses.load(Ordering::Relaxed) {
            return Err(StoreError::Write("read-only".to_owned()));
        }
        self.saved.lock().push(connection.clone());
        Ok(())
    }

    fn remove_connection(&self, id: &ConnectionId) -> Result<(), StoreError> {
        self.saved.lock().retain(|connection| connection.id() != id);
        Ok(())
    }
}

/// A vault in memory: the values saved for a connection and variable.
#[derive(Default)]
pub(super) struct MemoryVault {
    pub(super) values: Mutex<HashMap<(ConnectionId, ConnectionSecret), String>>,
    pub(super) refuses_write: AtomicBool,
    pub(super) refuses_clear: AtomicBool,
}

impl ConnectionVault for MemoryVault {
    fn load(
        &self,
        id: &ConnectionId,
        secret: &ConnectionSecret,
    ) -> Result<Option<String>, StoreError> {
        Ok(self
            .values
            .lock()
            .get(&(id.clone(), secret.clone()))
            .cloned())
    }

    fn save(
        &self,
        id: &ConnectionId,
        secret: &ConnectionSecret,
        value: &str,
    ) -> Result<(), StoreError> {
        if self.refuses_write.load(Ordering::Relaxed) {
            return Err(StoreError::Write("vault refused".to_owned()));
        }
        self.values
            .lock()
            .insert((id.clone(), secret.clone()), value.to_owned());
        Ok(())
    }

    fn clear(&self, id: &ConnectionId, secret: &ConnectionSecret) -> Result<(), StoreError> {
        if self.refuses_clear.load(Ordering::Relaxed) {
            return Err(StoreError::Write("vault refused".to_owned()));
        }
        self.values.lock().remove(&(id.clone(), secret.clone()));
        Ok(())
    }
}

/// A native dialog the test controls.
pub(super) struct FakeConsent {
    pub(super) allow: bool,
    pub(super) seen: Mutex<Vec<(String, Vec<String>)>>,
}

impl FakeConsent {
    pub(super) fn new(allow: bool) -> Self {
        Self {
            allow,
            seen: Mutex::new(Vec::new()),
        }
    }
}

#[async_trait]
impl ConnectionConsent for FakeConsent {
    async fn confirm_local(
        &self,
        command: &ConnectionCommand,
        args: &[ConnectionArgument],
    ) -> bool {
        self.seen.lock().push((
            command.as_str().to_owned(),
            args.iter().map(|arg| arg.as_str().to_owned()).collect(),
        ));
        self.allow
    }
}
