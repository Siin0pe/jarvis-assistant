//! A fake MCP launcher: sessions that answer at once, crash on demand and
//! count their starts and stops.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;
use jarvis_protocol::{
    CallCard, CallRefusal, EngineError, Lang, McpLauncher, McpServerSpec, McpSession, NoticeSender,
    PluginId, PluginStore, PluginTokens, ProcessExit, RecordedSettings, SecretValues, SettingDecl,
    SettingKind, SettingValue, StoreError, ToolCall, ToolContent, ToolOutcome, ToolResult,
    ToolSpec, TurnId,
};
use parking_lot::Mutex;
use serde_json::json;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

/// What the fake does with one server, by its command.
#[derive(Default)]
pub(crate) struct FakeLauncher {
    /// Each command's tools.
    pub(crate) tools: Mutex<HashMap<String, Vec<String>>>,
    /// Starts still to refuse, by command.
    pub(crate) refuse: Mutex<HashMap<String, usize>>,
    /// Starts that never end, by command.
    pub(crate) hang: Mutex<Vec<String>>,
    /// Starts that panic, by command: a bug inside Jarvis's plugin task.
    pub(crate) panic: Mutex<Vec<String>>,
    /// The running sessions' crash switches, by command.
    crash: Mutex<HashMap<String, watch::Sender<Option<ProcessExit>>>>,
    /// The notice channel of the latest start.
    pub(crate) notices: Mutex<Option<NoticeSender>>,
    /// The environment of the latest start.
    pub(crate) env: Mutex<Vec<(String, String)>>,
    /// The accounts port the latest server was given.
    pub(crate) accounts: Mutex<Option<PluginTokens>>,
    /// The language passed to each tool call on sessions started here.
    pub(crate) call_langs: Arc<Mutex<Vec<Lang>>>,
    pub(crate) starts: AtomicUsize,
    pub(crate) stops: Arc<AtomicUsize>,
}

impl FakeLauncher {
    pub(crate) fn with(servers: &[(&str, &[&str])]) -> Arc<Self> {
        let launcher = Self::default();
        for (command, tools) in servers {
            launcher.tools.lock().insert(
                (*command).to_owned(),
                tools.iter().map(|tool| (*tool).to_owned()).collect(),
            );
        }
        Arc::new(launcher)
    }

    /// Makes the running server of `command` crash with `line`.
    pub(crate) fn crash(&self, command: &str, line: &str) {
        let crash = self.crash.lock().get(command).cloned();
        let crash = crash.expect("no running server");
        crash.send_replace(Some(ProcessExit {
            status: "exit status: 3".to_owned(),
            last_error_line: Some(line.to_owned()),
        }));
    }

    pub(crate) fn starts(&self) -> usize {
        self.starts.load(Ordering::SeqCst)
    }

    pub(crate) fn accounts(&self) -> Option<PluginTokens> {
        self.accounts.lock().clone()
    }

    pub(crate) fn stops(&self) -> usize {
        self.stops.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl McpLauncher for FakeLauncher {
    async fn start(
        &self,
        _plugin_id: &PluginId,
        server: &McpServerSpec,
        notices: NoticeSender,
    ) -> Result<Box<dyn McpSession>, EngineError> {
        self.starts.fetch_add(1, Ordering::SeqCst);
        *self.notices.lock() = Some(notices);
        self.env.lock().clone_from(&server.env);
        (*self.accounts.lock()).clone_from(&server.accounts);
        assert!(
            !self.panic.lock().contains(&server.command),
            "the fake launcher panics on request"
        );
        if self.hang.lock().contains(&server.command) {
            std::future::pending::<()>().await;
        }
        let refused = {
            let mut refuse = self.refuse.lock();
            match refuse.get_mut(&server.command) {
                Some(left) if *left > 0 => {
                    *left -= 1;
                    true
                }
                _ => false,
            }
        };
        if refused {
            return Err(EngineError::Mcp {
                plugin_id: PluginId::new("x"),
                name: server.name.clone(),
                reason: "cannot start: refused".to_owned(),
            });
        }
        let tools = self
            .tools
            .lock()
            .get(&server.command)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|name| ToolSpec {
                name,
                description: "a tool".to_owned(),
                input_schema: json!({"type": "object"}),
            })
            .collect();
        let (crash, exit) = watch::channel(None);
        self.crash.lock().insert(server.command.clone(), crash);
        Ok(Box::new(FakeSession {
            tools,
            exit,
            stopped: CancellationToken::new(),
            stops: Arc::clone(&self.stops),
            call_langs: Arc::clone(&self.call_langs),
        }))
    }
}

struct FakeSession {
    tools: Vec<ToolSpec>,
    exit: watch::Receiver<Option<ProcessExit>>,
    stopped: CancellationToken,
    stops: Arc<AtomicUsize>,
    call_langs: Arc<Mutex<Vec<Lang>>>,
}

#[async_trait]
impl McpSession for FakeSession {
    fn tools(&self) -> &[ToolSpec] {
        &self.tools
    }

    fn refusal(&self, _call: &ToolCall) -> Option<CallRefusal> {
        None
    }

    fn card(&self, _call: &ToolCall, _object: Option<&str>, _lang: Lang) -> Option<CallCard> {
        None
    }

    async fn call(
        &self,
        _turn_id: &TurnId,
        lang: Lang,
        call: &ToolCall,
        _cancel: CancellationToken,
    ) -> ToolResult {
        self.call_langs.lock().push(lang);
        ToolResult {
            call_id: call.id.clone(),
            content: vec![ToolContent::Text {
                text: format!("ran {}", call.tool),
            }],
            outcome: ToolOutcome::Done,
            undo: None,
            receipt: None,
            awaits: None,
            recorded: None,
            names: None,
        }
    }

    async fn stopped(&self) -> ProcessExit {
        let mut exit = self.exit.clone();
        tokio::select! {
            () = self.stopped.cancelled() => ProcessExit {
                status: "stopped".to_owned(),
                last_error_line: None,
            },
            crashed = async {
                // The guard is dropped before any other wait.
                let found = exit.wait_for(Option::is_some).await.map(|exit| exit.clone());
                match found {
                    Ok(Some(exit)) => exit,
                    _ => std::future::pending().await,
                }
            } => crashed,
        }
    }

    async fn stop(&self) {
        if !self.stopped.is_cancelled() {
            self.stops.fetch_add(1, Ordering::SeqCst);
            self.stopped.cancel();
        }
    }
}

/// Records each choice `PluginStore::save_enabled` is given, or fails;
/// keeps the settings in memory, its secrets apart as the credential store
/// does.
#[derive(Default)]
pub(crate) struct FakePluginStore {
    pub(crate) saved: Mutex<Vec<(String, bool)>>,
    pub(crate) fail: bool,
    /// The plain values, by plugin and key.
    pub(crate) values: Mutex<BTreeMap<(String, String), SettingValue>>,
    /// The secrets, by plugin and key.
    pub(crate) secrets: Mutex<BTreeMap<(String, String), SettingValue>>,
    /// How many times a secret's value was read.
    pub(crate) secret_reads: AtomicUsize,
    /// Fails every read of the settings.
    pub(crate) unreadable: bool,
}

impl PluginStore for FakePluginStore {
    fn save_enabled(&self, plugin_id: &PluginId, enabled: bool) -> Result<(), StoreError> {
        if self.fail {
            return Err(StoreError::Write("disk full".to_owned()));
        }
        self.saved.lock().push((plugin_id.to_string(), enabled));
        Ok(())
    }

    fn settings(
        &self,
        plugin_id: &PluginId,
        decls: &[SettingDecl],
        secrets: SecretValues,
    ) -> Result<RecordedSettings, StoreError> {
        if self.unreadable {
            return Err(StoreError::Read("locked".to_owned()));
        }
        let mut recorded = RecordedSettings::default();
        for decl in decls {
            let key = (plugin_id.to_string(), decl.key.clone());
            if decl.kind == SettingKind::Secret {
                let Some(value) = self.secrets.lock().get(&key).cloned() else {
                    continue;
                };
                recorded.secrets_set.push(decl.key.clone());
                if secrets == SecretValues::Read {
                    self.secret_reads.fetch_add(1, Ordering::SeqCst);
                    recorded.values.insert(decl.key.clone(), value);
                }
            } else if let Some(value) = self.values.lock().get(&key) {
                recorded.values.insert(decl.key.clone(), value.clone());
            }
        }
        Ok(recorded)
    }

    fn save_settings(
        &self,
        plugin_id: &PluginId,
        decls: &[SettingDecl],
        values: &BTreeMap<String, Option<SettingValue>>,
    ) -> Result<(), StoreError> {
        if self.fail {
            return Err(StoreError::Write("disk full".to_owned()));
        }
        for (key, value) in values {
            let secret = decls
                .iter()
                .any(|decl| &decl.key == key && decl.kind == SettingKind::Secret);
            let mut place = if secret {
                self.secrets.lock()
            } else {
                self.values.lock()
            };
            let at = (plugin_id.to_string(), key.clone());
            match value {
                Some(value) => place.insert(at, value.clone()),
                None => place.remove(&at),
            };
        }
        Ok(())
    }
}
