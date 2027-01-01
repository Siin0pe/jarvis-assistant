//! Non-blocking turn interruption (ADR-0241): a new request starts at once
//! even when the interrupted engine refuses to finish, `turn.ended` fires
//! exactly once before the next `turn.started`, late writes/results/cards/
//! measures/speech from the closed turn are ignored, and profile switches,
//! session changes, updates and shutdown still wait for draining tasks.

use crate::support::orchestrator as support;
use crate::support::permissions as gates;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use futures::stream::{self, BoxStream, StreamExt};
use jarvis_core::{
    Cards, EventBus, Memory, Orchestrator, OrchestratorPorts, OwnFolders, PermissionGate,
    PlanFacts, PlanGate, SessionManager, Turns, Verdict,
};
use jarvis_protocol::mock::{MockMemoryStore, MockSessionStore, MockSettingsStore, MockVoiceLink};
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Engine, EngineError, EngineEvent, Event, EventEnvelope,
    Lang, ModelProfileId, PlanId, PluginEngineSpec, PluginId, PluginNoticeMessage, TokenUsage,
    ToolCall, ToolCallId, ToolContent, ToolOutcome, ToolResult, TurnContext, TurnId, TurnStatus,
    UserDecision, VoiceLink,
};
use parking_lot::Mutex;
use support::{
    FakeCards, FakeProfiles, FixedClock, ask, config, done, eventually, next, said,
    setup_engine_with_cards, setup_engine_with_voice, until, until_ended, wake,
};
use tokio::sync::{Notify, mpsc};
use tokio_util::sync::CancellationToken;

/// The events a turn's channel holds before the relay reads them, more than
/// any test pushes at once.
const HELD_EVENTS: usize = 16;

/// An engine whose turns ignore cancellation and stream only what the test
/// pushes into each turn's channel, so a test can hold an interrupted turn
/// open or emit late events after closure.
#[derive(Default)]
struct LeakyEngine {
    turns: Mutex<Vec<Option<mpsc::Sender<EngineEvent>>>>,
}

impl LeakyEngine {
    fn send(&self, index: usize, event: EngineEvent) {
        let turns = self.turns.lock();
        let Some(turn) = turns[index].as_ref() else {
            panic!("turn {index} was released");
        };
        if let Err(err) = turn.try_send(event) {
            panic!("turn {index} takes no event: {err}");
        }
    }

    /// Drops the channel of turn `index`, letting its stream finish draining.
    fn release(&self, index: usize) {
        self.turns.lock()[index] = None;
    }
}

#[async_trait]
impl Engine for LeakyEngine {
    fn run_turn(
        &self,
        _context: TurnContext,
        _cancel: CancellationToken,
    ) -> BoxStream<'static, EngineEvent> {
        let (tx, rx) = mpsc::channel(HELD_EVENTS);
        self.turns.lock().push(Some(tx));
        stream::unfold(rx, |mut rx| async move {
            let event = rx.recv().await?;
            Some((event, rx))
        })
        .boxed()
    }

    async fn register(&self, _plugin: PluginEngineSpec) -> Result<(), EngineError> {
        Ok(())
    }

    async fn unregister(&self, _plugin_id: &PluginId) {}

    fn take_notices(&self) -> Option<mpsc::Receiver<(PluginId, PluginNoticeMessage)>> {
        None
    }
}

/// First turn waits for `panic_now` (ignoring cancel) and then panics; later
/// turns answer normally.
struct PanicAfterInterruptEngine {
    first: AtomicBool,
    panic_now: Arc<Notify>,
}

#[async_trait]
impl Engine for PanicAfterInterruptEngine {
    fn run_turn(
        &self,
        _context: TurnContext,
        _cancel: CancellationToken,
    ) -> BoxStream<'static, EngineEvent> {
        if self.first.swap(false, Ordering::AcqRel) {
            let panic_now = Arc::clone(&self.panic_now);
            stream::once(async move {
                panic_now.notified().await;
                panic!("draining turn panicked");
            })
            .boxed()
        } else {
            stream::iter([
                EngineEvent::TextDelta("Suite.".to_owned()),
                done(TurnStatus::Done),
            ])
            .boxed()
        }
    }

    async fn register(&self, _plugin: PluginEngineSpec) -> Result<(), EngineError> {
        Ok(())
    }

    async fn unregister(&self, _plugin_id: &PluginId) {}

    fn take_notices(&self) -> Option<mpsc::Receiver<(PluginId, PluginNoticeMessage)>> {
        None
    }
}

/// Builds an orchestrator with `engine`, returning the profiles double too.
fn setup_with_profiles(
    engine: Arc<dyn Engine>,
    voice_output: bool,
) -> (Arc<Orchestrator>, Arc<FakeProfiles>) {
    let bus = EventBus::new();
    let voice = Arc::new(MockVoiceLink::default());
    let profiles = Arc::new(FakeProfiles::new());
    let sessions = Arc::new(SessionManager::new(Arc::new(MockSessionStore::new())));
    let orchestrator = Arc::new(Orchestrator::new(
        OrchestratorPorts {
            engine,
            judge: Arc::new(jarvis_protocol::mock::MockSpeechJudge::new(Vec::new())),
            voice,
            profiles: profiles.clone(),
            cards: Arc::new(FakeCards::default()),
            settings: Arc::new(MockSettingsStore::new(voice_output)),
            sessions,
            memory: Arc::new(Memory::new(Arc::new(MockMemoryStore::new()))),
            clock: Arc::new(FixedClock),
        },
        bus,
        config(voice_output),
    ));
    (orchestrator, profiles)
}

/// Spawns a real `PermissionGate::review` for `files.delete` on `turn_id`.
fn open_delete_card(
    gate: &Arc<PermissionGate>,
    turn_id: &TurnId,
) -> tokio::task::JoinHandle<Vec<jarvis_core::Reviewed>> {
    let gate = Arc::clone(gate);
    let turn_id = turn_id.clone();
    tokio::spawn(async move {
        let call = ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new("jarvis.files"),
            tool: "files.delete".to_owned(),
            arguments: serde_json::json!({ "path": "/docs/a.txt" }),
            decision: None,
            summary: None,
            label: None,
        };
        let settings_now = HashMap::new();
        let plugins_off = HashMap::new();
        let named = HashMap::new();
        let facts = PlanFacts {
            lang: Lang::Fr,
            untrusted_sources: &[],
            settings_now: &settings_now,
            plugins_off: &plugins_off,
            named: &named,
            earlier_ids: &[],
            found: &[],
        };
        gate.review(&turn_id, vec![call], &facts, &CancellationToken::new())
            .await
    })
}

/// Positions and statuses of every `turn.ended` for `turn_id` in `seen`.
fn ends_of(seen: &[EventEnvelope], turn_id: &TurnId) -> Vec<(usize, TurnStatus)> {
    seen.iter()
        .enumerate()
        .filter_map(|(idx, envelope)| {
            (envelope.turn_id.as_ref() == Some(turn_id))
                .then_some(&envelope.event)
                .and_then(|event| match event {
                    Event::TurnEnded { status, .. } => Some((idx, *status)),
                    _ => None,
                })
        })
        .collect()
}

#[tokio::test]
async fn a_new_request_starts_without_waiting_for_a_hung_interrupted_turn() {
    let engine = Arc::new(LeakyEngine::default());
    let (orchestrator, mut events, _voice) = setup_engine_with_voice(engine.clone(), true);

    let first = orchestrator.submit(ask("premier")).await.unwrap();
    engine.send(0, EngineEvent::TextDelta("En cours".to_owned()));
    while !matches!(next(&mut events).await.event, Event::TurnDelta { .. }) {}

    // The first turn's engine ignores cancel and never finishes.
    let asked = Instant::now();
    let second = orchestrator.submit(ask("deuxième")).await.unwrap();
    let took = asked.elapsed();
    assert!(took < Duration::from_millis(200), "replaced in {took:?}");

    engine.send(1, EngineEvent::TextDelta("Prêt.".to_owned()));
    engine.send(1, done(TurnStatus::Done));
    engine.release(1);

    let seen = until_ended(&mut events, &second).await;
    let first_ends = ends_of(&seen, &first);
    let second_start = seen
        .iter()
        .position(|envelope| {
            envelope.turn_id.as_ref() == Some(&second)
                && matches!(envelope.event, Event::TurnStarted { .. })
        })
        .unwrap();

    assert_eq!(first_ends.len(), 1, "{seen:?}");
    assert_eq!(first_ends[0].1, TurnStatus::Interrupted);
    assert!(
        first_ends[0].0 < second_start,
        "first turn.ended must precede second turn.started: {seen:?}"
    );
    let session = orchestrator.session();
    assert_eq!(session.turns.len(), 2);
    assert_eq!(session.turns[0].status, TurnStatus::Interrupted);
    assert_eq!(session.turns[0].output, "En cours");
    assert_eq!(session.turns[1].status, TurnStatus::Done);
    assert_eq!(session.turns[1].output, "Prêt.");
}

#[tokio::test]
async fn an_engine_ending_on_no_end_still_has_its_turn_closed() {
    let engine = Arc::new(LeakyEngine::default());
    let (orchestrator, mut events, _voice) = setup_engine_with_voice(engine.clone(), false);

    let turn = orchestrator.submit(ask("premier")).await.unwrap();
    engine.send(0, done(TurnStatus::WaitingPermission));

    let seen = until_ended(&mut events, &turn).await;
    let ends = ends_of(&seen, &turn);
    assert_eq!(ends.len(), 1, "{seen:?}");
    assert_eq!(ends[0].1, TurnStatus::Failed);
}

/// An engine whose turn is cancelled in the very poll that ends it, so the
/// relay reads `done` with its token already cancelled.
struct CancelledAsDoneEngine;

#[async_trait]
impl Engine for CancelledAsDoneEngine {
    fn run_turn(
        &self,
        _context: TurnContext,
        cancel: CancellationToken,
    ) -> BoxStream<'static, EngineEvent> {
        stream::once(async move {
            cancel.cancel();
            done(TurnStatus::Done)
        })
        .boxed()
    }

    async fn register(&self, _plugin: PluginEngineSpec) -> Result<(), EngineError> {
        Ok(())
    }

    async fn unregister(&self, _plugin_id: &PluginId) {}

    fn take_notices(&self) -> Option<mpsc::Receiver<(PluginId, PluginNoticeMessage)>> {
        None
    }
}

#[tokio::test]
async fn a_turn_done_as_it_is_cancelled_says_the_voice_reads_none_of_it() {
    let engine = Arc::new(CancelledAsDoneEngine);
    let (orchestrator, mut events, _voice) = setup_engine_with_voice(engine, true);

    let turn = orchestrator.submit(ask("premier")).await.unwrap();
    let seen = until_ended(&mut events, &turn).await;

    assert!(
        seen.iter()
            .any(|envelope| matches!(envelope.event, Event::SpeechSentence { end: None })),
        "{seen:?}"
    );
    assert_eq!(ends_of(&seen, &turn)[0].1, TurnStatus::Done);
}

#[tokio::test]
async fn a_panicking_interrupted_turn_publishes_only_one_turn_ended() {
    let panic_now = Arc::new(Notify::new());
    let engine = Arc::new(PanicAfterInterruptEngine {
        first: AtomicBool::new(true),
        panic_now: Arc::clone(&panic_now),
    });
    let (orchestrator, mut events, _voice) = setup_engine_with_voice(engine, false);

    let first = orchestrator.submit(ask("premier")).await.unwrap();
    orchestrator.interrupt(&first).await.unwrap();
    // Trigger the panic in the draining task after the core already closed it.
    panic_now.notify_one();
    tokio::time::sleep(Duration::from_millis(20)).await;

    let second = orchestrator.submit(ask("deuxième")).await.unwrap();
    let seen = until_ended(&mut events, &second).await;
    let first_ends: Vec<TurnStatus> = ends_of(&seen, &first)
        .into_iter()
        .map(|(_, status)| status)
        .collect();
    assert_eq!(first_ends, [TurnStatus::Interrupted]);
    assert_eq!(
        orchestrator.session().turns[0].status,
        TurnStatus::Interrupted
    );
}

#[tokio::test]
async fn late_text_tool_result_and_measures_from_closed_turn_are_ignored() {
    let engine = Arc::new(LeakyEngine::default());
    let (orchestrator, mut events, _voice) = setup_engine_with_voice(engine.clone(), false);

    let first = orchestrator.submit(ask("un")).await.unwrap();
    engine.send(0, EngineEvent::TextDelta("Avant.".to_owned()));
    engine.send(0, EngineEvent::Speed(15.0));
    while !matches!(next(&mut events).await.event, Event::TurnDelta { .. }) {}

    let second = orchestrator.submit(ask("deux")).await.unwrap();
    until(&mut events, |envelope| {
        envelope.turn_id.as_ref() == Some(&second)
            && matches!(envelope.event, Event::TurnStarted { .. })
    })
    .await;

    engine.send(1, EngineEvent::TextDelta("Nouveau.".to_owned()));
    engine.send(1, EngineEvent::Speed(42.0));
    until(&mut events, |envelope| {
        envelope.turn_id.as_ref() == Some(&second)
            && matches!(envelope.event, Event::TurnDelta { .. })
    })
    .await;

    // Late writes from the interrupted first turn must all be ignored.
    let late_call = ToolCall {
        id: ToolCallId::new("late-1"),
        plugin_id: PluginId::new("jarvis.files"),
        tool: "files.search".to_owned(),
        arguments: serde_json::json!({}),
        decision: None,
        summary: None,
        label: None,
    };
    let late_result = ToolResult {
        call_id: ToolCallId::new("late-1"),
        content: vec![ToolContent::Text {
            text: "late".to_owned(),
        }],
        outcome: ToolOutcome::Done,
        undo: None,
        awaits: None,
        receipt: None,
        recorded: None,
        names: None,
    };
    engine.send(0, EngineEvent::TextDelta(" En retard.".to_owned()));
    engine.send(0, EngineEvent::ToolUse(late_call));
    engine.send(
        0,
        EngineEvent::ToolResult {
            result: late_result,
            duration: Some(Duration::from_millis(5)),
        },
    );
    engine.send(0, EngineEvent::Speed(1.0));
    engine.send(
        0,
        EngineEvent::Done {
            status: TurnStatus::Done,
            error: None,
            usage: Some(TokenUsage {
                prompt_tokens: 9_999,
                completion_tokens: 9_999,
                tokens_per_second: Some(1.0),
            }),
        },
    );
    engine.release(0);

    engine.send(
        1,
        EngineEvent::Done {
            status: TurnStatus::Done,
            error: None,
            usage: Some(TokenUsage {
                prompt_tokens: 100,
                completion_tokens: 50,
                tokens_per_second: Some(42.0),
            }),
        },
    );
    engine.release(1);

    let rest = until_ended(&mut events, &second).await;
    assert_eq!(
        rest.iter()
            .filter(|envelope| envelope.turn_id.as_ref() == Some(&first))
            .collect::<Vec<_>>(),
        Vec::<&EventEnvelope>::new(),
        "no late event for the closed turn: {rest:?}"
    );

    let session = orchestrator.session();
    assert_eq!(session.turns[0].output, "Avant.");
    assert_eq!(session.turns[0].tool_calls, Vec::new());
    assert_eq!(session.turns[0].tool_results, Vec::new());
    assert_eq!(session.turns[0].status, TurnStatus::Interrupted);
    assert_eq!(session.turns[1].output, "Nouveau.");
    assert_eq!(session.turns[1].status, TurnStatus::Done);

    let measures = orchestrator.measures();
    assert_eq!(measures.tokens_per_second, Some(42.0));
    assert_eq!(measures.context_used_tokens, 150);
}

/// A result of the call `id`, with its receipt (ADR-0239).
fn with_receipt(id: &str, receipt: &str) -> EngineEvent {
    EngineEvent::ToolResult {
        result: ToolResult {
            call_id: ToolCallId::new(id),
            content: Vec::new(),
            outcome: ToolOutcome::Done,
            undo: None,
            receipt: Some(receipt.to_owned()),
            awaits: None,
            recorded: None,
            names: None,
        },
        duration: None,
    }
}

#[tokio::test]
async fn an_interrupted_turn_keeps_the_receipt_of_what_was_done_and_gives_none_to_the_next() {
    let engine = Arc::new(LeakyEngine::default());
    let (orchestrator, mut events, _voice) = setup_engine_with_voice(engine.clone(), false);

    orchestrator.submit(ask("un")).await.unwrap();
    engine.send(0, with_receipt("c1", "Rappel créé : « pain »"));
    until(&mut events, |envelope| {
        matches!(envelope.event, Event::ToolResult { .. })
    })
    .await;

    let second = orchestrator.submit(ask("deux")).await.unwrap();
    engine.send(0, with_receipt("c2", "Rappel créé : « lait »"));
    engine.release(0);
    engine.send(1, done(TurnStatus::Done));
    engine.release(1);
    until_ended(&mut events, &second).await;

    // What was done stays said; what ends after the interruption is ignored,
    // as every late result, and never shows under the next request.
    let session = orchestrator.session();
    let receipts = |turn: usize| -> Vec<Option<&str>> {
        let results = session.turns[turn].tool_results.iter();
        results.map(|result| result.receipt.as_deref()).collect()
    };
    assert_eq!(receipts(0), [Some("Rappel créé : « pain »")]);
    assert_eq!(receipts(1), []);
}

#[tokio::test]
async fn a_spoken_yes_after_interruption_never_accepts_the_old_turns_card() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let voice = Arc::new(MockVoiceLink::default());
    let gate = Arc::new(
        PermissionGate::new(
            bus.clone(),
            Arc::new(gates::Paths),
            Arc::new(gates::Saved::default()),
            OwnFolders {
                data: gates::DATA,
                models: gates::MODELS,
                installation: &[gates::INSTALLATION],
            },
            gates::settings(),
            Arc::new(jarvis_protocol::mock::known_services()),
        )
        .unwrap(),
    );
    gate.register(&PluginId::new("jarvis.files"), gates::policies());
    let sessions = Arc::new(SessionManager::new(Arc::new(MockSessionStore::new())));
    let orchestrator = Arc::new(Orchestrator::new(
        OrchestratorPorts {
            engine: Arc::new(LeakyEngine::default()),
            judge: Arc::new(jarvis_protocol::mock::MockSpeechJudge::new(Vec::new())),
            voice: voice.clone(),
            profiles: Arc::new(FakeProfiles::new()),
            cards: gate.clone(),
            settings: Arc::new(MockSettingsStore::new(false)),
            sessions,
            memory: Arc::new(Memory::new(Arc::new(MockMemoryStore::new()))),
            clock: Arc::new(FixedClock),
        },
        bus,
        config(false),
    ));
    let _listener = orchestrator.listen().unwrap();
    wake(&orchestrator, &mut events).await;

    let first = orchestrator.submit(ask("supprime a.txt")).await.unwrap();
    let review_task = open_delete_card(&gate, &first);
    let request = until(&mut events, |envelope| {
        matches!(envelope.event, Event::PermissionRequest { .. })
    })
    .await
    .pop()
    .unwrap();
    let Event::PermissionRequest { request } = request.event else {
        panic!("expected PermissionRequest");
    };
    let plan_id: PlanId = request.plan.id;
    assert_eq!(gate.pending().len(), 1);

    // Interrupt while the old turn's engine hangs: its card drops immediately.
    orchestrator.interrupt(&first).await.unwrap();
    assert_eq!(gate.pending(), Vec::new());
    assert_eq!(
        gate.try_handle(Command::PermissionDecide {
            plan_id: plan_id.clone(),
            decision: UserDecision::AllowOnce,
            rejected: Vec::new(),
        })
        .await
        .unwrap(),
        CommandOutcome::Rejected {
            error: CommandError::UnknownPlan { plan_id }
        }
    );

    // A spoken « oui » after the interruption starts a new turn instead of
    // accepting the closed turn's card.
    voice.emit(said("Oui.", Lang::Fr));
    let started = until(&mut events, |envelope| {
        matches!(envelope.event, Event::TurnStarted { .. })
    })
    .await
    .pop()
    .unwrap();
    assert_ne!(started.turn_id.as_ref(), Some(&first));

    let reviewed = review_task.await.unwrap();
    assert!(
        reviewed
            .iter()
            .all(|item| !matches!(item.verdict, Verdict::Allow)),
        "the closed card must not allow its call: {reviewed:?}"
    );
}

#[tokio::test]
async fn a_late_first_sentence_of_an_interrupted_turn_is_dropped_and_the_next_turn_is_not_cut() {
    let engine = Arc::new(LeakyEngine::default());
    let (orchestrator, mut events, voice) = setup_engine_with_voice(engine.clone(), true);

    let first = orchestrator.submit(ask("premier")).await.unwrap();
    // Interrupt before turn 1 speaks its first sentence.
    let second = orchestrator.submit(ask("deuxième")).await.unwrap();
    assert_eq!(voice.stops(), 1);

    // Simulate an in-flight first sentence of turn 1 reaching the voice late.
    voice
        .speak(
            "Première phrase en retard.".to_owned(),
            first.clone(),
            Lang::Fr,
        )
        .await
        .unwrap();

    // Turn 2 answers and speaks normally.
    engine.send(1, EngineEvent::TextDelta("Deuxième réponse.".to_owned()));
    engine.send(1, done(TurnStatus::Done));
    engine.release(1);
    until_ended(&mut events, &second).await;

    // Now turn 1 finishes draining: no second stop fires to cut turn 2.
    engine.send(0, done(TurnStatus::Interrupted));
    engine.release(0);
    eventually(|| voice.ended().contains(&first)).await;

    assert_eq!(voice.stops(), 1, "no second stop when the old task drains");
    assert_eq!(
        voice.spoken(),
        [(second, "Deuxième réponse.".to_owned(), Lang::Fr)]
    );
}

#[tokio::test]
async fn profile_select_waits_for_a_draining_turn() {
    let engine = Arc::new(LeakyEngine::default());
    let (orchestrator, profiles) = setup_with_profiles(engine.clone(), false);

    let first = orchestrator.submit(ask("premier")).await.unwrap();
    orchestrator.interrupt(&first).await.unwrap();

    let switching = {
        let orchestrator = Arc::clone(&orchestrator);
        tokio::spawn(async move {
            orchestrator
                .try_handle(Command::ProfileSelect {
                    profile: ModelProfileId::new("light"),
                })
                .await
                .unwrap()
        })
    };
    tokio::time::sleep(Duration::from_millis(30)).await;
    assert_eq!(
        profiles.selected(),
        Vec::<ModelProfileId>::new(),
        "profile switch must wait for the draining turn"
    );

    engine.release(0);
    assert_eq!(switching.await.unwrap(), CommandOutcome::Accepted);
    assert_eq!(profiles.selected(), [ModelProfileId::new("light")]);
}

#[tokio::test]
async fn close_session_waits_for_a_draining_turn() {
    // `close_session` is also what `Jarvis::stop` calls when quitting.
    let engine = Arc::new(LeakyEngine::default());
    let (orchestrator, _events, _voice) = setup_engine_with_voice(engine.clone(), false);
    let first = orchestrator.submit(ask("premier")).await.unwrap();
    let open_id = orchestrator.session_id().unwrap();
    orchestrator.interrupt(&first).await.unwrap();

    let closing = {
        let orchestrator = Arc::clone(&orchestrator);
        tokio::spawn(async move { orchestrator.close_session().await })
    };
    tokio::time::sleep(Duration::from_millis(30)).await;
    assert_eq!(
        orchestrator.session_id(),
        Some(open_id),
        "close_session must wait for the draining turn"
    );
    engine.release(0);
    closing.await.unwrap();
    assert_eq!(orchestrator.session_id(), None);
}

#[tokio::test]
async fn history_resume_waits_for_a_draining_turn() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let voice = Arc::new(MockVoiceLink::default());
    let engine = Arc::new(LeakyEngine::default());
    let sessions = Arc::new(SessionManager::new(Arc::new(MockSessionStore::new())));
    let orchestrator = setup_engine_with_cards(
        engine.clone(),
        voice,
        bus,
        false,
        sessions,
        Arc::new(FakeCards::default()),
    );
    let recorded_turn = orchestrator.submit(ask("ancien")).await.unwrap();
    engine.send(0, done(TurnStatus::Done));
    engine.release(0);
    until_ended(&mut events, &recorded_turn).await;
    let recorded = orchestrator.session_id().unwrap();
    orchestrator.close_session().await;

    let current = orchestrator.submit(ask("nouveau")).await.unwrap();
    let current_session = orchestrator.session_id().unwrap();
    orchestrator.interrupt(&current).await.unwrap();

    let resuming = {
        let orchestrator = Arc::clone(&orchestrator);
        let session_id = recorded.clone();
        tokio::spawn(async move {
            orchestrator
                .try_handle(Command::HistoryResume { session_id })
                .await
                .unwrap()
        })
    };
    tokio::time::sleep(Duration::from_millis(30)).await;
    assert_eq!(
        orchestrator.session_id(),
        Some(current_session),
        "history.resume must wait for the draining turn"
    );
    engine.release(1);
    assert_eq!(resuming.await.unwrap(), CommandOutcome::Accepted);
    assert_eq!(orchestrator.session_id(), Some(recorded));
}

#[tokio::test]
async fn update_install_waits_for_a_draining_turn() {
    let engine = Arc::new(LeakyEngine::default());
    let (orchestrator, _events, _voice) = setup_engine_with_voice(engine.clone(), false);
    let first = orchestrator.submit(ask("premier")).await.unwrap();
    orchestrator.interrupt(&first).await.unwrap();

    let started = Arc::new(AtomicBool::new(false));
    let installing = {
        let orchestrator = Arc::clone(&orchestrator);
        let started = Arc::clone(&started);
        tokio::spawn(async move {
            let work = Box::pin(async move {
                started.store(true, Ordering::SeqCst);
            });
            orchestrator.between_turns(work).await
        })
    };
    tokio::time::sleep(Duration::from_millis(30)).await;
    assert!(
        !started.load(Ordering::SeqCst),
        "install must wait for the draining turn"
    );
    assert_eq!(
        orchestrator.submit(ask("pendant")).await,
        Err(CommandError::UpdateInstalling)
    );
    engine.release(0);
    assert!(installing.await.unwrap());
    assert!(started.load(Ordering::SeqCst));
}
