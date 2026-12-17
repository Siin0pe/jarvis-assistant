//! The HUD's event feed on a test bus, to watch it live: the real
//! window, the real feed and Tauri channel, but a bus fed by this example
//! instead of Jarvis. It replays `jarvis-protocol`'s `full_turn` scenario
//! in a loop and, in the middle of each answer, publishes a burst of sound
//! levels at once, three times what the bus keeps: the HUD falls behind, and its feed reloads the state, the answer so far included.
//!
//! Development only: `npm run dev` in `crates/jarvis-shell`, then
//! `cargo run -p jarvis-shell --example feed_bus`.

use std::sync::Arc;
use std::time::Duration;

use jarvis_core::{EVENTS_KEPT, EventBus};
use jarvis_protocol::mock::{outcomes, scenarios};
use jarvis_protocol::{Event, Lang, ListenState, Session, SessionId, Turn, TurnId, TurnStatus};
use jarvis_shell_lib::{CoreState, Feeds, Snapshots, builder};
use parking_lot::Mutex;

/// Levels published at once: past what the bus keeps, even after a batch
/// of them reached the HUD.
const BURST: usize = 3 * EVENTS_KEPT;

/// What the test core published, for its snapshots.
#[derive(Default)]
struct TestCore {
    /// The bus's `seq` once the last event applied was published.
    seq: u64,
    listen: Option<ListenState>,
    turn: Option<Turn>,
}

impl TestCore {
    fn apply(&mut self, turn_id: Option<&TurnId>, event: &Event) {
        match event {
            Event::ListenState { state } => self.listen = Some(*state),
            Event::TurnStarted { input } => {
                self.turn = turn_id.map(|id| Turn {
                    id: id.clone(),
                    session_id: SessionId::new("feed-bus"),
                    input: input.clone(),
                    lang: Lang::Fr,
                    output: String::new(),
                    status: TurnStatus::Running,
                    tool_calls: Vec::new(),
                    tool_results: Vec::new(),
                    latency: None,
                    started_at_ms: jarvis_protocol::Timestamp::new(0),
                    ended_at_ms: None,
                });
            }
            Event::TurnDelta { text } => {
                if let Some(turn) = &mut self.turn {
                    turn.output.push_str(text);
                }
            }
            Event::TurnEnded { status, .. } => {
                if let Some(turn) = &mut self.turn {
                    turn.status = *status;
                }
            }
            _ => {}
        }
    }
}

struct Snapshot(Arc<Mutex<TestCore>>);

impl Snapshots for Snapshot {
    fn snapshot(&self) -> CoreState {
        let core = self.0.lock();
        let mut status = outcomes::at_rest();
        status.listen = core.listen.unwrap_or(status.listen);
        status.session_id = core.turn.as_ref().map(|turn| turn.session_id.clone());
        status.active_turn = core
            .turn
            .as_ref()
            .filter(|turn| turn.status == TurnStatus::Running)
            .map(|turn| turn.id.clone());
        let session = core.turn.clone().map(|turn| Session {
            id: turn.session_id.clone(),
            turns: vec![turn],
            profile: status.profile.clone(),
            created_at_ms: jarvis_protocol::Timestamp::new(0),
            updated_at_ms: jarvis_protocol::Timestamp::new(0),
        });
        CoreState {
            seq: core.seq,
            session,
            status,
        }
    }
}

/// Publishes the scenario forever, at its pace, with a burst mid-answer.
async fn play(bus: EventBus, core: Arc<Mutex<TestCore>>) {
    let scenario = scenarios::full_turn();
    loop {
        let mut previous = scenario.first().map_or(0, |e| e.ts_ms.get());
        let mut deltas = 0;
        for envelope in &scenario {
            tokio::time::sleep(Duration::from_millis(envelope.ts_ms.get() - previous)).await;
            previous = envelope.ts_ms.get();
            core.lock()
                .apply(envelope.turn_id.as_ref(), &envelope.event);
            bus.publish(envelope.turn_id.clone(), envelope.event.clone());
            if matches!(envelope.event, Event::TurnDelta { .. }) {
                deltas += 1;
                if deltas == 3 {
                    for level in 0..BURST {
                        let level = u8::try_from(level % 100).unwrap_or(0);
                        bus.publish(
                            None,
                            Event::VoiceLevel {
                                input: 0,
                                output: level,
                            },
                        );
                    }
                }
            }
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

fn main() -> anyhow::Result<()> {
    let bus = EventBus::new();
    let core = Arc::new(Mutex::new(TestCore::default()));
    let feeds = Feeds::new(bus.clone(), Arc::new(Snapshot(Arc::clone(&core))));
    builder(feeds)
        .setup(move |_| {
            tauri::async_runtime::spawn(play(bus, core));
            Ok(())
        })
        .run(tauri::generate_context!())?;
    Ok(())
}
