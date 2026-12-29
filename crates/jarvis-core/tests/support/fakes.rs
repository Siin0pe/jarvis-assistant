//! Doubles of the agent loop's ports: a scripted model, recorded tools and
//! a configurable gate. Shared by the loop's test files.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use futures::StreamExt;
use jarvis_core::{
    AgentLoop, PlanFacts, PlanGate, RegisteredTool, Reviewed, ToolExecutor, Verdict,
};
use jarvis_protocol::ToolOutcome;
pub(crate) use jarvis_protocol::mock::{MockAnswer as Answer, MockChatModel};
use jarvis_protocol::{
    Awaits, ChatEvent, ChatFinish, ChatMessage, Decision, Engine, EngineError, EngineEvent,
    FinishReason, Lang, Localized, MailUse, ModelProfile, ModelProfileId, PluginEngineSpec,
    PluginId, PluginNoticeMessage, ProfileOrigin, RequestedToolCall, SaidResult, SaidTurn,
    SessionId, TokenUsage, ToolCall, ToolCallId, ToolContent, ToolResult, ToolSpec, Turn,
    TurnContext, TurnId, TurnStatus, UserInput,
};
use parking_lot::Mutex;
use serde_json::json;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

/// A model that plays `answers` in order (the protocol's mock).
pub(crate) fn model(answers: Vec<Answer>) -> Arc<MockChatModel> {
    Arc::new(MockChatModel::new(answers))
}

/// Text events.
pub(crate) fn text(parts: &[&str]) -> Vec<ChatEvent> {
    parts
        .iter()
        .map(|part| ChatEvent::Text((*part).to_owned()))
        .collect()
}

/// The model's final answer.
pub(crate) fn says(parts: &[&str]) -> Answer {
    let mut events = text(parts);
    events.push(finished(FinishReason::Stop, Vec::new()));
    Answer::Events(events)
}

/// The model asks for tool calls `(name, arguments)`.
pub(crate) fn calls(calls: &[(&str, &str)]) -> Answer {
    let requested = calls
        .iter()
        .enumerate()
        .map(|(index, (name, arguments))| RequestedToolCall {
            id: format!("m{index}"),
            name: (*name).to_owned(),
            arguments: (*arguments).to_owned(),
        })
        .collect();
    Answer::Events(vec![finished(FinishReason::ToolCalls, requested)])
}

pub(crate) fn finished(reason: FinishReason, tool_calls: Vec<RequestedToolCall>) -> ChatEvent {
    ChatEvent::Finished(ChatFinish {
        reason,
        tool_calls,
        usage: Some(TokenUsage {
            prompt_tokens: 100,
            completion_tokens: 10,
            tokens_per_second: Some(20.0),
        }),
    })
}

/// How a fake tool behaves.
#[derive(Debug, Clone)]
pub(crate) enum Behavior {
    /// Returns this content.
    Returns(Vec<ToolContent>),
    /// Returns this content, with the names of the objects it lists.
    Named(Vec<ToolContent>, BTreeMap<String, String>),
    /// Returns this content after running this long.
    Takes(Duration, Vec<ToolContent>),
    /// Fails with this message.
    Fails(String),
    /// Refuses with this message: its server ran nothing (ADR-0182).
    Unrun(String),
    /// Succeeds, and waits for the user's answer.
    Asks(Awaits),
    /// Succeeds, with the answer to say to the user.
    Writes(Localized),
    /// Never answers.
    Hangs,
}

/// Tools that record their calls.
#[derive(Debug, Default)]
pub(crate) struct FakeTools {
    pub(crate) tools: Mutex<Vec<(RegisteredTool, Behavior)>>,
    pub(crate) calls: Mutex<Vec<ToolCall>>,
    /// What came of the user's words with each call that had some.
    pub(crate) heard: Mutex<Vec<(String, Vec<SaidTurn>)>>,
    pub(crate) langs: Mutex<Vec<Lang>>,
    pub(crate) cancelled: Mutex<Vec<CancellationToken>>,
    pub(crate) registered: Mutex<Vec<PluginId>>,
}

impl FakeTools {
    pub(crate) fn new(tools: &[(&str, &str, Behavior)]) -> Arc<Self> {
        let tools = tools
            .iter()
            .map(|(plugin, name, behavior)| {
                (
                    RegisteredTool {
                        plugin_id: PluginId::new(*plugin),
                        spec: ToolSpec {
                            name: (*name).to_owned(),
                            description: format!("The {name} tool"),
                            input_schema: json!({ "type": "object" }),
                        },
                    },
                    behavior.clone(),
                )
            })
            .collect();
        Arc::new(Self {
            tools: Mutex::new(tools),
            ..Self::default()
        })
    }

    pub(crate) fn called(&self) -> Vec<String> {
        self.calls
            .lock()
            .iter()
            .map(|call| call.tool.clone())
            .collect()
    }
}

/// A tool returning `text`.
pub(crate) fn returns(text: &str) -> Behavior {
    Behavior::Returns(vec![ToolContent::Text {
        text: text.to_owned(),
    }])
}

/// A tool returning `text`, with `names` of the objects it lists.
pub(crate) fn returns_named(text: &str, names: &[(&str, &str)]) -> Behavior {
    Behavior::Named(
        vec![ToolContent::Text {
            text: text.to_owned(),
        }],
        names
            .iter()
            .map(|(id, name)| ((*id).to_owned(), (*name).to_owned()))
            .collect(),
    )
}

/// A tool failing with `error`.
pub(crate) fn fails(error: &str) -> Behavior {
    Behavior::Fails(error.to_owned())
}

#[async_trait]
impl ToolExecutor for FakeTools {
    async fn call_with_said(
        &self,
        turn_id: &TurnId,
        lang: Lang,
        said: &[SaidTurn],
        call: &ToolCall,
        cancel: CancellationToken,
    ) -> SaidResult {
        if !said.is_empty() {
            self.heard.lock().push((call.tool.clone(), said.to_vec()));
        }
        let unrun = self.tools.lock().iter().any(|(tool, behavior)| {
            tool.spec.name == call.tool && matches!(behavior, Behavior::Unrun(_))
        });
        SaidResult {
            result: self.call(turn_id, lang, call, cancel).await,
            unrun,
        }
    }

    async fn tools(&self) -> Vec<RegisteredTool> {
        self.tools
            .lock()
            .iter()
            .map(|(tool, _)| tool.clone())
            .collect()
    }

    async fn call(
        &self,
        _turn_id: &TurnId,
        lang: Lang,
        call: &ToolCall,
        cancel: CancellationToken,
    ) -> ToolResult {
        // A tool logs as a plugin's host will: its lines must carry the turn.
        tracing::info!(tool = %call.tool, "the fake tool ran");
        self.calls.lock().push(call.clone());
        self.langs.lock().push(lang);
        self.cancelled.lock().push(cancel);
        let behavior = self
            .tools
            .lock()
            .iter()
            .find(|(tool, _)| tool.spec.name == call.tool)
            .map(|(_, behavior)| behavior.clone())
            .expect("unknown tool called");
        match behavior {
            Behavior::Returns(content) => ToolResult {
                call_id: call.id.clone(),
                content,
                outcome: ToolOutcome::Done,
                undo: None,
                receipt: None,
                awaits: None,
                answer: None,
                names: None,
            },
            Behavior::Named(content, names) => ToolResult {
                call_id: call.id.clone(),
                content,
                outcome: ToolOutcome::Done,
                undo: None,
                receipt: None,
                awaits: None,
                answer: None,
                names: Some(names),
            },
            Behavior::Takes(duration, content) => {
                tokio::time::sleep(duration).await;
                ToolResult {
                    call_id: call.id.clone(),
                    content,
                    outcome: ToolOutcome::Done,
                    undo: None,
                    receipt: None,
                    awaits: None,
                    answer: None,
                    names: None,
                }
            }
            Behavior::Asks(awaits) => ToolResult {
                call_id: call.id.clone(),
                content: vec![ToolContent::Text {
                    text: "asked".to_owned(),
                }],
                outcome: ToolOutcome::Done,
                undo: None,
                awaits: Some(awaits),
                receipt: None,
                answer: None,
                names: None,
            },
            Behavior::Writes(answer) => ToolResult {
                call_id: call.id.clone(),
                content: vec![ToolContent::Text {
                    text: "for the model".to_owned(),
                }],
                outcome: ToolOutcome::Done,
                undo: None,
                awaits: None,
                answer: Some(answer),
                receipt: None,
                names: None,
            },
            Behavior::Fails(message) | Behavior::Unrun(message) => ToolResult {
                call_id: call.id.clone(),
                content: vec![ToolContent::Text { text: message }],
                outcome: ToolOutcome::Failed,
                undo: None,
                receipt: None,
                awaits: None,
                answer: None,
                names: None,
            },
            Behavior::Hangs => std::future::pending().await,
        }
    }

    async fn register(&self, plugin: &PluginEngineSpec) -> Result<(), EngineError> {
        self.registered.lock().push(plugin.plugin_id.clone());
        Ok(())
    }

    async fn unregister(&self, plugin_id: &PluginId) {
        self.registered
            .lock()
            .retain(|registered| registered != plugin_id);
    }

    fn take_notices(&self) -> Option<mpsc::Receiver<(PluginId, PluginNoticeMessage)>> {
        None
    }
}

/// A gate that allows everything but the tools it refuses, and records the
/// plans it reviews.
#[derive(Debug, Default)]
pub(crate) struct FakeGate {
    pub(crate) refuse: Vec<String>,
    pub(crate) hang: bool,
    /// Drops this call from its answer, to test a gate that forgets one.
    pub(crate) forget: Option<String>,
    /// The tools it lets run unseen, outside any turn.
    pub(crate) unseen: Vec<String>,
    /// Asks every call on a card, which the user allows.
    pub(crate) confirm: bool,
    /// The tools the user set to « Jamais ».
    pub(crate) never: Vec<String>,
    pub(crate) plans: Mutex<Vec<Vec<ToolCall>>>,
    /// The names each plan's calls carry, as the gate received them.
    pub(crate) named: Mutex<Vec<HashMap<ToolCallId, String>>>,
    /// The earlier-id call ids each plan carried, as the gate received them.
    pub(crate) earlier_ids: Mutex<Vec<Vec<ToolCallId>>>,
    /// The plugins each plan turns on that the user left off, by name.
    pub(crate) plugins_off: Mutex<Vec<String>>,
    /// The slow tools, each saying « {lang:?}: {tool} » as it starts.
    pub(crate) slow: Vec<String>,
    /// The tools whose `/id` must come from a tool result (ADR-0112).
    pub(crate) ids: Vec<String>,
    /// The tools that give figures that change.
    pub(crate) live: Vec<String>,
    /// The tools that change nothing.
    pub(crate) reads: Vec<String>,
    /// What each of these tools does for mails.
    pub(crate) mail: Vec<(&'static str, MailUse)>,
    /// The tools that receive what the user said (ADR-0182, ADR-0191).
    pub(crate) hears: Vec<String>,
    /// The tools whose result is text from outside.
    pub(crate) untrusted: Vec<String>,
    /// The tools of outside text each plan was told were read before it.
    pub(crate) sources: Mutex<Vec<Vec<String>>>,
    /// The tool that opens the attached files of each extension, by its
    /// argument `path`.
    pub(crate) opens: Vec<(&'static str, &'static str)>,
}

impl FakeGate {
    pub(crate) fn allowing() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub(crate) fn plans(&self) -> Vec<Vec<String>> {
        self.plans
            .lock()
            .iter()
            .map(|plan| plan.iter().map(|call| call.tool.clone()).collect())
            .collect()
    }
}

#[async_trait]
impl PlanGate for FakeGate {
    fn changes_nothing(&self, call: &ToolCall) -> bool {
        self.reads.contains(&call.tool)
    }

    async fn review(
        &self,
        _turn_id: &TurnId,
        calls: Vec<ToolCall>,
        facts: &PlanFacts<'_>,
        _cancel: &CancellationToken,
    ) -> Vec<Reviewed> {
        self.plans.lock().push(calls.clone());
        self.sources.lock().push(facts.untrusted_sources.to_vec());
        self.named.lock().push(facts.named.clone());
        self.earlier_ids.lock().push(facts.earlier_ids.to_vec());
        self.plugins_off
            .lock()
            .extend(facts.plugins_off.values().cloned());
        if self.hang {
            std::future::pending::<()>().await;
        }
        calls
            .into_iter()
            .filter(|call| self.forget.as_ref() != Some(&call.tool))
            .map(|mut call| {
                // As the real gate: a link is always asked on a card.
                let link_refused =
                    call.tool == "connections.link" && self.refuse.contains(&call.tool);
                if self.confirm || link_refused {
                    call.decision = Some(Decision::Ask);
                }
                let verdict = if self.refuse.contains(&call.tool) {
                    Verdict::UserRefused
                } else {
                    Verdict::Allow
                };
                Reviewed { call, verdict }
            })
            .collect()
    }

    /// Only for a refused change, as the real gate gives one.
    fn receipt(
        &self,
        call: &ToolCall,
        outcome: ToolOutcome,
        _name: Option<&str>,
        _lang: Lang,
    ) -> Option<String> {
        (outcome == ToolOutcome::Refused && !self.changes_nothing(call))
            .then(|| "Une action".to_owned())
    }

    async fn unseen(&self, call: ToolCall, _lang: Lang) -> Option<ToolCall> {
        self.unseen.contains(&call.tool).then_some(call)
    }

    fn slow(&self, call: &ToolCall, lang: Lang) -> Option<String> {
        self.slow
            .contains(&call.tool)
            .then(|| format!("{lang:?}: {}", call.tool))
    }

    fn live_data(&self, _plugin: &PluginId, tool: &str) -> bool {
        self.live.iter().any(|live| live == tool)
    }

    fn mail(&self, _plugin: &PluginId, tool: &str) -> Option<MailUse> {
        self.mail
            .iter()
            .find(|(known, _)| *known == tool)
            .map(|&(_, mail)| mail)
    }

    fn hears(&self, _plugin: &PluginId, tool: &str) -> bool {
        self.hears.iter().any(|heard| heard == tool)
    }

    fn changes_heard(&self, tool: &str) -> bool {
        self.hears.iter().any(|heard| heard == tool) && !self.reads.iter().any(|read| read == tool)
    }

    fn opens(&self, _plugin: &PluginId, tool: &str, extension: &str) -> Option<String> {
        self.opens
            .contains(&(extension, tool))
            .then(|| "path".to_owned())
    }

    fn reads_file(&self, call: &ToolCall) -> Option<String> {
        let opens = self.opens.iter().any(|(_, tool)| *tool == call.tool);
        let path = call.arguments.get("path")?.as_str()?;
        opens.then(|| path.to_owned())
    }

    fn untrusted_output(&self, call: &ToolCall) -> bool {
        self.untrusted.contains(&call.tool)
    }

    fn never(&self, tool: &str) -> bool {
        self.never.iter().any(|never| never == tool)
    }

    fn ids(&self, call: &ToolCall) -> Vec<String> {
        if self.ids.contains(&call.tool) {
            vec!["/id".to_owned()]
        } else {
            Vec::new()
        }
    }

    fn looks_up(&self, call: &ToolCall) -> bool {
        self.reads.contains(&call.tool)
    }
}

pub(crate) fn profile() -> ModelProfile {
    ModelProfile {
        name: ModelProfileId::new("standard"),
        origin: ProfileOrigin::Manual,
        base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
        model: "model.gguf".into(),
        mmproj: None,
        ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
        local: true,
    }
}

pub(crate) fn turn(id: &str, input: UserInput, output: &str) -> Turn {
    Turn {
        id: TurnId::new(id),
        session_id: SessionId::new("s1"),
        input,
        lang: Lang::Fr,
        output: output.to_owned(),
        status: TurnStatus::Done,
        tool_calls: Vec::new(),
        tool_results: Vec::new(),
        latency: None,
        started_at_ms: jarvis_protocol::Timestamp::new(0),
        ended_at_ms: None,
    }
}

/// The context of a turn asking `request`, after `history`.
pub(crate) fn context(request: &str, history: Vec<Turn>) -> TurnContext {
    let current = turn(
        "t9",
        UserInput::Text {
            attachments: None,
            text: request.to_owned(),
        },
        "",
    );
    TurnContext {
        history: history.into_iter().map(Arc::new).collect(),
        turn: current,
        profile: profile(),
        extra_context: Vec::new(),
        now_ms: jarvis_protocol::Timestamp::new(1_796_373_000_000),
        time_zone: "Europe/Paris".into(),
        // A system no machine of the project runs: it can only come from here.
        os: "freebsd".into(),
        thinking: false,
        action: None,
    }
}

/// Runs a turn to its end and returns its events.
pub(crate) async fn run(engine: &AgentLoop, context: TurnContext) -> Vec<EngineEvent> {
    tokio::time::timeout(
        Duration::from_secs(60),
        engine
            .run_turn(context, CancellationToken::new())
            .collect::<Vec<_>>(),
    )
    .await
    .expect("the turn never ended")
}

/// Whether a call of `events` ended refused by the user.
pub(crate) fn refused_by_user(events: &[EngineEvent]) -> bool {
    events.iter().any(|event| {
        matches!(event, EngineEvent::ToolResult { result, .. }
        if result.outcome == ToolOutcome::Refused
            && result.content.iter().any(|part| {
                matches!(part, ToolContent::Text { text } if text.contains("the user refused"))
            }))
    })
}

pub(crate) fn status(events: &[EngineEvent]) -> (TurnStatus, Option<String>) {
    match events.last() {
        Some(EngineEvent::Done { status, error, .. }) => (*status, error.clone()),
        other => panic!("the stream did not end with Done: {other:?}"),
    }
}

/// The real loop over the doubles.
pub(crate) fn agent(
    model: &Arc<MockChatModel>,
    tools: &Arc<FakeTools>,
    gate: &Arc<FakeGate>,
) -> AgentLoop {
    AgentLoop::new(model.clone(), tools.clone(), gate.clone())
}

/// The names of the tools offered in a request.
pub(crate) fn tool_names(request: &jarvis_protocol::ChatRequest) -> Vec<&str> {
    request
        .tools
        .iter()
        .map(|tool| tool.name.as_str())
        .collect()
}

/// Twelve steps with a different call each: the same one would end the turn
/// sooner.
pub(crate) fn twelve_searches() -> Vec<Answer> {
    (0..12)
        .map(|n| calls(&[("files.search", &format!(r#"{{"page":{n}}}"#))]))
        .collect()
}

/// The text of a message, images left out.
pub(crate) fn text_of(message: &ChatMessage) -> String {
    match message {
        ChatMessage::System(text)
        | ChatMessage::Context(text)
        | ChatMessage::Assistant { text, .. }
        | ChatMessage::Tool { text, .. } => text.clone(),
        ChatMessage::User(parts) => parts
            .iter()
            .filter_map(|part| match part {
                ToolContent::Text { text } => Some(text.clone()),
                ToolContent::Image { .. } | ToolContent::ResourceLink { .. } => None,
            })
            .collect(),
    }
}

/// What Jarvis told the model beside the words of the current request: the
/// time, the memories, its own context.
pub(crate) fn told(request: &jarvis_protocol::ChatRequest) -> String {
    let context = request
        .messages
        .iter()
        .find(|message| matches!(message, ChatMessage::Context(_)));
    text_of(context.expect("a context"))
}
