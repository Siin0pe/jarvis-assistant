//! Adjacent read-only calls of a plan run together in the turn's task, while
//! changes, core tools, unknown effects and refused calls stay sequential as
//! barriers (ADR-0168, JAR-656).

use crate::support::fakes;
use crate::support::permissions as perm;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use fakes::{FakeGate, calls, context, run, says, status, text_of};
use futures::StreamExt;
use jarvis_core::{
    AgentLoop, EventBus, OwnFolders, PermissionGate, PlanFacts, PlanGate, RegisteredTool, Reviewed,
    ToolExecutor, Verdict,
};
use jarvis_protocol::{
    ChatMessage, Engine, EngineError, EngineEvent, Lang, PluginEngineSpec, PluginId,
    PluginNoticeMessage, ToolAsk, ToolCall, ToolCallId, ToolContent, ToolEffect, ToolOutcome,
    ToolPolicy, ToolResult, ToolSpec, TurnId, TurnStatus,
};
use parking_lot::Mutex;
use serde_json::json;
use tokio::sync::{Barrier, Notify, mpsc};
use tokio_util::sync::CancellationToken;

/// How one scripted tool runs when called.
#[derive(Clone)]
enum Action {
    /// Waits at `barrier` so the call finishes only if its peer runs alongside it.
    Barrier(Arc<Barrier>, String),
    /// Sleeps on tokio's clock, then succeeds with `text`.
    Takes(Duration, String),
    /// Fails with `message`.
    Fails(String),
    /// Signals `started`, waits forever, and increments `dropped` when dropped.
    Hangs {
        started: Arc<Notify>,
        dropped: Arc<AtomicUsize>,
    },
}

/// Lifecycle entry recorded by [`ScriptedTools`].
#[derive(Debug, Clone, PartialEq, Eq)]
struct Trace {
    at: tokio::time::Instant,
    tool: String,
    kind: TraceKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TraceKind {
    Start,
    End,
}

/// Counts one dropped hanging future so cancellation tests prove no detached
/// task survived.
struct DropCounter(Arc<AtomicUsize>);

impl Drop for DropCounter {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn make_result(call_id: ToolCallId, outcome: ToolOutcome, text: String) -> ToolResult {
    ToolResult {
        call_id,
        content: vec![ToolContent::Text { text }],
        outcome,
        undo: None,
        awaits: None,
        answer: None,
        receipt: None,
        names: None,
    }
}

/// Tools with barriers, timings, concurrency counters and cancellation probes.
struct ScriptedTools {
    specs: Vec<RegisteredTool>,
    actions: HashMap<String, Action>,
    in_flight: AtomicUsize,
    max_in_flight: AtomicUsize,
    traces: Mutex<Vec<Trace>>,
    tokens: Mutex<Vec<CancellationToken>>,
}

impl ScriptedTools {
    fn new(entries: Vec<(&str, &str, Action)>) -> Arc<Self> {
        let mut specs = Vec::with_capacity(entries.len());
        let mut actions = HashMap::with_capacity(entries.len());
        for (plugin, name, action) in entries {
            specs.push(RegisteredTool {
                plugin_id: PluginId::new(plugin),
                spec: ToolSpec {
                    name: name.to_owned(),
                    description: format!("The {name} tool"),
                    input_schema: json!({ "type": "object" }),
                },
            });
            actions.insert(name.to_owned(), action);
        }
        Arc::new(Self {
            specs,
            actions,
            in_flight: AtomicUsize::new(0),
            max_in_flight: AtomicUsize::new(0),
            traces: Mutex::new(Vec::new()),
            tokens: Mutex::new(Vec::new()),
        })
    }

    fn traces(&self) -> Vec<Trace> {
        self.traces.lock().clone()
    }

    fn max_in_flight(&self) -> usize {
        self.max_in_flight.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl ToolExecutor for ScriptedTools {
    async fn tools(&self) -> Vec<RegisteredTool> {
        self.specs.clone()
    }

    async fn call(
        &self,
        _turn_id: &TurnId,
        _lang: Lang,
        call: &ToolCall,
        cancel: CancellationToken,
    ) -> ToolResult {
        let now_in_flight = self.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
        self.max_in_flight
            .fetch_max(now_in_flight, Ordering::SeqCst);
        self.tokens.lock().push(cancel);
        self.traces.lock().push(Trace {
            at: tokio::time::Instant::now(),
            tool: call.tool.clone(),
            kind: TraceKind::Start,
        });
        let action = self.actions.get(&call.tool).cloned();
        let result = match action {
            Some(Action::Barrier(barrier, text)) => {
                barrier.wait().await;
                make_result(call.id.clone(), ToolOutcome::Done, text)
            }
            Some(Action::Takes(duration, text)) => {
                tokio::time::sleep(duration).await;
                make_result(call.id.clone(), ToolOutcome::Done, text)
            }
            Some(Action::Fails(message)) => {
                make_result(call.id.clone(), ToolOutcome::Failed, message)
            }
            Some(Action::Hangs { started, dropped }) => {
                let _guard = DropCounter(dropped);
                started.notify_one();
                std::future::pending().await
            }
            None => make_result(
                call.id.clone(),
                ToolOutcome::Failed,
                format!("unknown tool {}", call.tool),
            ),
        };
        self.in_flight.fetch_sub(1, Ordering::SeqCst);
        self.traces.lock().push(Trace {
            at: tokio::time::Instant::now(),
            tool: call.tool.clone(),
            kind: TraceKind::End,
        });
        result
    }

    async fn register(&self, _plugin: &PluginEngineSpec) -> Result<(), EngineError> {
        Ok(())
    }

    async fn unregister(&self, _plugin_id: &PluginId) {}

    fn take_notices(&self) -> Option<mpsc::Receiver<(PluginId, PluginNoticeMessage)>> {
        None
    }
}

/// A gate that flags configured tools as read-only and untrusted, and records
/// the `untrusted_sources` seen on every reviewed plan.
#[derive(Default)]
struct UntrustedReadsGate {
    reads: Vec<String>,
    untrusted: Vec<String>,
    seen_untrusted: Mutex<Vec<Vec<String>>>,
}

#[async_trait]
impl PlanGate for UntrustedReadsGate {
    async fn review(
        &self,
        _turn_id: &TurnId,
        calls: Vec<ToolCall>,
        facts: &PlanFacts<'_>,
        _cancel: &CancellationToken,
    ) -> Vec<Reviewed> {
        self.seen_untrusted
            .lock()
            .push(facts.untrusted_sources.to_vec());
        calls
            .into_iter()
            .map(|call| Reviewed {
                call,
                verdict: Verdict::Allow,
            })
            .collect()
    }

    fn changes_nothing(&self, call: &ToolCall) -> bool {
        self.reads.contains(&call.tool)
    }

    fn untrusted_output(&self, call: &ToolCall) -> bool {
        self.untrusted.contains(&call.tool)
    }
}

fn policy(name: &str, effect: ToolEffect) -> ToolPolicy {
    ToolPolicy {
        name: name.to_owned(),
        effect,
        confirm_when: None,
        shallow: false,
        summary: None,
        paths: Vec::new(),
        path_lookup: None,
        ids: Vec::new(),
        always_allow_by: None,
        content_by: None,
        untrusted_output: false,
        hears_request: false,
        mail: None,
        opens: Vec::new(),
        slow: None,
        suggestion: None,
        label: None,
        receipt: None,
        card: Vec::new(),
    }
}

fn tool_results(events: &[EngineEvent]) -> Vec<(ToolOutcome, String, Option<Duration>)> {
    events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::ToolResult { result, duration } => {
                let text = match result.content.first() {
                    Some(ToolContent::Text { text }) => text.clone(),
                    _ => String::new(),
                };
                Some((result.outcome, text, *duration))
            }
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn two_adjacent_reads_waiting_on_each_other_both_finish() {
    let barrier = Arc::new(Barrier::new(2));
    let tools = ScriptedTools::new(vec![
        (
            "jarvis.agenda",
            "agenda.list",
            Action::Barrier(Arc::clone(&barrier), "Réunion à 10 h".to_owned()),
        ),
        (
            "jarvis.mail",
            "mail.list",
            Action::Barrier(barrier, "1 mail non lu".to_owned()),
        ),
    ]);
    let model = fakes::model(vec![
        calls(&[("agenda.list", "{}"), ("mail.list", "{}")]),
        says(&["Réunion à 10 h et un mail."]),
    ]);
    let gate = Arc::new(FakeGate {
        reads: vec!["agenda.list".to_owned(), "mail.list".to_owned()],
        ..FakeGate::default()
    });
    let engine = AgentLoop::new(model, tools.clone(), gate.clone());

    let events = tokio::time::timeout(
        Duration::from_secs(5),
        engine
            .run_turn(
                context("agenda et mails ?", vec![]),
                CancellationToken::new(),
            )
            .collect::<Vec<_>>(),
    )
    .await
    .expect("two adjacent reads deadlocked instead of running together");

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(gate.plans(), [vec!["agenda.list", "mail.list"]]);
    assert_eq!(tools.max_in_flight(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_change_between_two_reads_waits_for_the_first_and_holds_the_second() {
    let step = Duration::from_millis(20);
    let tools = ScriptedTools::new(vec![
        ("jarvis.test", "read.a", Action::Takes(step, "a".to_owned())),
        ("jarvis.test", "read.b", Action::Takes(step, "b".to_owned())),
        (
            "jarvis.test",
            "write.x",
            Action::Takes(step, "written".to_owned()),
        ),
        ("jarvis.test", "read.c", Action::Takes(step, "c".to_owned())),
        ("jarvis.test", "read.d", Action::Takes(step, "d".to_owned())),
    ]);
    let model = fakes::model(vec![
        calls(&[
            ("read.a", "{}"),
            ("read.b", "{}"),
            ("write.x", "{}"),
            ("read.c", "{}"),
            ("read.d", "{}"),
        ]),
        says(&["Fait."]),
    ]);
    let gate = Arc::new(FakeGate {
        reads: vec![
            "read.a".to_owned(),
            "read.b".to_owned(),
            "read.c".to_owned(),
            "read.d".to_owned(),
        ],
        ..FakeGate::default()
    });
    let engine = AgentLoop::new(model, tools.clone(), gate);

    let started = tokio::time::Instant::now();
    let events = run(&engine, context("lis, écris, relis", vec![])).await;
    assert_eq!(status(&events).0, TurnStatus::Done);
    // Two parallel reads (20 ms) + one change barrier (20 ms) + two parallel reads (20 ms).
    assert_eq!(started.elapsed(), Duration::from_millis(60));

    let traces = tools.traces();
    let time_of = |tool: &str, kind: TraceKind| -> Duration {
        traces
            .iter()
            .find(|trace| trace.tool == tool && trace.kind == kind)
            .expect("recorded trace")
            .at
            .duration_since(started)
    };
    assert_eq!(time_of("read.a", TraceKind::Start), Duration::ZERO);
    assert_eq!(time_of("read.b", TraceKind::Start), Duration::ZERO);
    assert_eq!(time_of("write.x", TraceKind::Start), step);
    assert!(time_of("read.a", TraceKind::End) <= time_of("write.x", TraceKind::Start));
    assert!(time_of("read.b", TraceKind::End) <= time_of("write.x", TraceKind::Start));
    assert_eq!(time_of("read.c", TraceKind::Start), step * 2);
    assert_eq!(time_of("read.d", TraceKind::Start), step * 2);
    assert!(time_of("write.x", TraceKind::End) <= time_of("read.c", TraceKind::Start));
    assert!(time_of("write.x", TraceKind::End) <= time_of("read.d", TraceKind::Start));
}

#[tokio::test(start_paused = true)]
async fn two_changes_never_run_at_the_same_time() {
    let step = Duration::from_millis(20);
    let tools = ScriptedTools::new(vec![
        (
            "jarvis.test",
            "write.a",
            Action::Takes(step, "a".to_owned()),
        ),
        (
            "jarvis.test",
            "write.b",
            Action::Takes(step, "b".to_owned()),
        ),
    ]);
    let model = fakes::model(vec![
        calls(&[("write.a", "{}"), ("write.b", "{}")]),
        says(&["Fait."]),
    ]);
    let engine = AgentLoop::new(model, tools.clone(), FakeGate::allowing());

    let started = tokio::time::Instant::now();
    let events = run(&engine, context("fais deux choses", vec![])).await;
    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(tools.max_in_flight(), 1);
    assert_eq!(started.elapsed(), step * 2);
}

#[tokio::test(start_paused = true)]
async fn results_and_untrusted_sources_keep_call_order_when_the_second_finishes_first() {
    let slow = Duration::from_millis(50);
    let fast = Duration::from_millis(5);
    let tools = ScriptedTools::new(vec![
        (
            "jarvis.mail",
            "mail.list",
            Action::Takes(slow, "mails".to_owned()),
        ),
        (
            "jarvis.websearch",
            "websearch.search",
            Action::Takes(fast, "web".to_owned()),
        ),
        (
            "jarvis.notes",
            "notes.add",
            Action::Takes(Duration::ZERO, "saved".to_owned()),
        ),
    ]);
    let model = fakes::model(vec![
        calls(&[("mail.list", "{}"), ("websearch.search", "{}")]),
        calls(&[("notes.add", "{}")]),
        says(&["Noté."]),
    ]);
    let gate = Arc::new(UntrustedReadsGate {
        reads: vec!["mail.list".to_owned(), "websearch.search".to_owned()],
        untrusted: vec!["mail.list".to_owned(), "websearch.search".to_owned()],
        ..UntrustedReadsGate::default()
    });
    let engine = AgentLoop::new(model.clone(), tools, gate.clone());

    let started = tokio::time::Instant::now();
    let events = run(&engine, context("mails et web", vec![])).await;
    assert_eq!(status(&events).0, TurnStatus::Done);
    // Ran concurrently: took max(50 ms, 5 ms), not 55 ms.
    assert_eq!(started.elapsed(), slow);

    let results = tool_results(&events);
    assert_eq!(
        results[..2],
        [
            (ToolOutcome::Done, "mails".to_owned(), Some(slow)),
            (ToolOutcome::Done, "web".to_owned(), Some(fast)),
        ]
    );

    // Model receives the tool messages in call order (`m0` then `m1`).
    let second_request = &model.requests()[1];
    let tail = &second_request.messages[second_request.messages.len() - 2..];
    assert_eq!(
        tail,
        [
            ChatMessage::Tool {
                call_id: "m0".to_owned(),
                text: "mails".to_owned(),
            },
            ChatMessage::Tool {
                call_id: "m1".to_owned(),
                text: "web".to_owned(),
            },
        ]
    );

    // Next plan's `untrusted_sources` carries the tools in call order, not completion order.
    let seen = gate.seen_untrusted.lock().clone();
    assert_eq!(
        seen,
        [
            Vec::<String>::new(),
            vec!["mail.list".to_owned(), "websearch.search".to_owned()],
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_failing_read_does_not_stop_the_other_reads() {
    let tools = ScriptedTools::new(vec![
        (
            "jarvis.mail",
            "mail.list",
            Action::Fails("imap down".to_owned()),
        ),
        (
            "jarvis.agenda",
            "agenda.list",
            Action::Takes(Duration::from_millis(20), "Réunion à 14 h".to_owned()),
        ),
    ]);
    let model = fakes::model(vec![
        calls(&[("mail.list", "{}"), ("agenda.list", "{}")]),
        says(&["Réunion à 14 h, mails indisponibles."]),
    ]);
    let gate = Arc::new(FakeGate {
        reads: vec!["mail.list".to_owned(), "agenda.list".to_owned()],
        ..FakeGate::default()
    });
    let engine = AgentLoop::new(model.clone(), tools, gate);

    let events = run(&engine, context("mails et agenda ?", vec![])).await;
    assert_eq!(status(&events).0, TurnStatus::Done);

    let outcomes: Vec<ToolOutcome> = tool_results(&events)
        .into_iter()
        .map(|(outcome, _, _)| outcome)
        .collect();
    assert_eq!(outcomes, [ToolOutcome::Failed, ToolOutcome::Done]);
    let second = &model.requests()[1];
    let tail = &second.messages[second.messages.len() - 2..];
    assert!(text_of(&tail[0]).contains("imap down"), "{tail:?}");
    assert_eq!(text_of(&tail[1]), "Réunion à 14 h");
}

#[tokio::test(start_paused = true)]
async fn a_read_past_30_s_times_out_without_losing_the_others() {
    let tools = ScriptedTools::new(vec![
        (
            "jarvis.websearch",
            "websearch.search",
            Action::Hangs {
                started: Arc::new(Notify::new()),
                dropped: Arc::new(AtomicUsize::new(0)),
            },
        ),
        (
            "jarvis.agenda",
            "agenda.list",
            Action::Takes(Duration::from_millis(10), "Rien aujourd'hui".to_owned()),
        ),
    ]);
    let model = fakes::model(vec![
        calls(&[("websearch.search", "{}"), ("agenda.list", "{}")]),
        says(&["Agenda vide, recherche trop longue."]),
    ]);
    let gate = Arc::new(FakeGate {
        reads: vec!["websearch.search".to_owned(), "agenda.list".to_owned()],
        ..FakeGate::default()
    });
    let engine = AgentLoop::new(model, tools, gate);

    let started = tokio::time::Instant::now();
    let events = run(&engine, context("web et agenda ?", vec![])).await;
    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(started.elapsed(), Duration::from_secs(30));

    let results = tool_results(&events);
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].0, ToolOutcome::Failed);
    assert!(results[0].1.contains("within 30 s"), "{:?}", results[0]);
    assert_eq!(results[1].0, ToolOutcome::Done);
    assert_eq!(results[1].1, "Rien aujourd'hui");
    assert_eq!(results[1].2, Some(Duration::from_millis(10)));
}

#[tokio::test]
async fn cancelling_stops_all_running_reads_within_200_ms() {
    let started_a = Arc::new(Notify::new());
    let started_b = Arc::new(Notify::new());
    let dropped = Arc::new(AtomicUsize::new(0));
    let tools = ScriptedTools::new(vec![
        (
            "jarvis.agenda",
            "agenda.list",
            Action::Hangs {
                started: Arc::clone(&started_a),
                dropped: Arc::clone(&dropped),
            },
        ),
        (
            "jarvis.mail",
            "mail.list",
            Action::Hangs {
                started: Arc::clone(&started_b),
                dropped: Arc::clone(&dropped),
            },
        ),
    ]);
    let model = fakes::model(vec![calls(&[("agenda.list", "{}"), ("mail.list", "{}")])]);
    let gate = Arc::new(FakeGate {
        reads: vec!["agenda.list".to_owned(), "mail.list".to_owned()],
        ..FakeGate::default()
    });
    let engine = AgentLoop::new(model, tools.clone(), gate);

    let cancel = CancellationToken::new();
    let mut stream = engine.run_turn(context("agenda et mails ?", vec![]), cancel.clone());
    // Wait until both `ToolUse` events have gone out and both tools are running.
    for _ in 0..2 {
        let event = tokio::time::timeout(Duration::from_secs(5), stream.next())
            .await
            .expect("the turn stalled before starting both reads")
            .expect("stream ended before both ToolUse");
        assert!(matches!(event, EngineEvent::ToolUse(_)), "{event:?}");
    }
    tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(started_a.notified(), started_b.notified());
    })
    .await
    .expect("both reads did not start");

    let cancelled_at = std::time::Instant::now();
    cancel.cancel();
    let done = tokio::time::timeout(Duration::from_secs(5), stream.next())
        .await
        .expect("no Done after cancel")
        .expect("stream ended without Done");
    let took = cancelled_at.elapsed();
    assert!(
        matches!(
            done,
            EngineEvent::Done {
                status: TurnStatus::Interrupted,
                ..
            }
        ),
        "{done:?}"
    );
    assert!(
        took < Duration::from_millis(200),
        "interrupted in {took:?}, past 200 ms"
    );
    assert_eq!(stream.next().await, None, "an event came after Done");

    let tokens = tools.tokens.lock().clone();
    assert_eq!(tokens.len(), 2);
    assert!(tokens.iter().all(CancellationToken::is_cancelled));
    // No detached task survived: both futures were dropped with the turn's task.
    assert_eq!(dropped.load(Ordering::SeqCst), 2);
}

#[tokio::test(start_paused = true)]
async fn only_allowed_reads_run_and_a_refused_call_stays_a_barrier() {
    let step = Duration::from_millis(20);
    let tools = ScriptedTools::new(vec![
        ("jarvis.test", "read.a", Action::Takes(step, "a".to_owned())),
        ("jarvis.test", "read.b", Action::Takes(step, "b".to_owned())),
        ("jarvis.test", "read.c", Action::Takes(step, "c".to_owned())),
    ]);
    let model = fakes::model(vec![
        calls(&[("read.a", "{}"), ("read.b", "{}"), ("read.c", "{}")]),
        says(&["Fait."]),
    ]);
    let gate = Arc::new(FakeGate {
        reads: vec![
            "read.a".to_owned(),
            "read.b".to_owned(),
            "read.c".to_owned(),
        ],
        refuse: vec!["read.b".to_owned()],
        ..FakeGate::default()
    });
    let engine = AgentLoop::new(model, tools.clone(), gate.clone());

    let started = tokio::time::Instant::now();
    let events = run(&engine, context("lis trois choses", vec![])).await;
    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(gate.plans(), [vec!["read.a", "read.b", "read.c"]]);
    assert_eq!(tools.max_in_flight(), 1);
    assert_eq!(started.elapsed(), step * 2);
    let called: Vec<String> = tools
        .traces()
        .into_iter()
        .filter(|trace| trace.kind == TraceKind::Start)
        .map(|trace| trace.tool)
        .collect();
    assert_eq!(called, ["read.a", "read.c"]);
    let outcomes: Vec<ToolOutcome> = tool_results(&events)
        .into_iter()
        .map(|(outcome, _, _)| outcome)
        .collect();
    assert_eq!(
        outcomes,
        [ToolOutcome::Done, ToolOutcome::Refused, ToolOutcome::Done]
    );
}

#[tokio::test(start_paused = true)]
async fn manifest_access_decides_parallelism_not_tool_name_and_core_tools_stay_alone() {
    let step = Duration::from_millis(20);
    // `files.apply` has a write-like name but reads (`effect.changes = false`);
    // `mail.read` has a read-like name but changes (`effect.changes = true`).
    let tools = ScriptedTools::new(vec![
        (
            "jarvis.test",
            "files.apply",
            Action::Takes(step, "applied".to_owned()),
        ),
        (
            "jarvis.test",
            "files.shallow",
            Action::Takes(step, "shallow".to_owned()),
        ),
        (
            "jarvis.test",
            "files.search",
            Action::Takes(step, "found".to_owned()),
        ),
        (
            "jarvis.test",
            "mail.read",
            Action::Takes(step, "mutated".to_owned()),
        ),
        (
            "jarvis.test",
            "agenda.list",
            Action::Takes(step, "events".to_owned()),
        ),
    ]);
    let model = fakes::model(vec![
        calls(&[
            ("files.apply", "{}"),
            ("files.shallow", "{}"),
            ("files.search", "{}"),
            ("mail.read", "{}"),
            ("agenda.list", "{}"),
            ("ui.show", r#"{"view":"large"}"#),
            ("files.apply", "{}"),
        ]),
        says(&["Tout est fait."]),
    ]);
    let gate = PermissionGate::new(
        EventBus::new(),
        Arc::new(perm::Paths),
        Arc::new(perm::Saved::default()),
        OwnFolders {
            data: perm::DATA,
            models: perm::MODELS,
            installation: &[perm::INSTALLATION],
        },
        perm::settings(),
        Arc::new(jarvis_protocol::mock::known_services()),
    )
    .unwrap();
    let engine = AgentLoop::new(model, tools.clone(), Arc::new(gate));
    engine
        .register(PluginEngineSpec {
            plugin_id: PluginId::new("jarvis.test"),
            servers: Vec::new(),
            skills: Vec::new(),
            tools: vec![
                policy("files.apply", perm::READ_EFFECT),
                policy("files.shallow", perm::READ_EFFECT),
                policy("files.search", perm::READ_EFFECT),
                policy(
                    "mail.read",
                    ToolEffect {
                        changes: true,
                        reversible: true,
                        leaves: false,
                        ask: ToolAsk::Never,
                    },
                ),
                policy("agenda.list", perm::READ_EFFECT),
            ],
        })
        .await
        .unwrap();

    let started = tokio::time::Instant::now();
    let events = run(&engine, context("tout en un plan", vec![])).await;
    assert_eq!(status(&events).0, TurnStatus::Done);
    // Batch 1: files.apply + files.shallow + files.search together (20 ms)
    // Barrier: mail.read alone (20 ms, despite its name)
    // Batch 2: agenda.list (20 ms)
    // Barrier: ui.show (core tool, instant, keeps agenda.list and the final files.apply apart)
    // Batch 3: files.apply (20 ms)
    assert_eq!(started.elapsed(), step * 4);
    assert_eq!(tools.max_in_flight(), 3);

    let traces = tools.traces();
    let agenda_end = traces
        .iter()
        .find(|trace| trace.tool == "agenda.list" && trace.kind == TraceKind::End)
        .unwrap()
        .at;
    let last_apply_start = traces
        .iter()
        .rfind(|trace| trace.tool == "files.apply" && trace.kind == TraceKind::Start)
        .unwrap()
        .at;
    assert!(
        agenda_end <= last_apply_start,
        "core tool ui.show must separate adjacent reads around it"
    );
}
