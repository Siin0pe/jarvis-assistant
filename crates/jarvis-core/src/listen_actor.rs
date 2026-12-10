//! PROTOTYPE (JAR-294, not for `main`): [`ListenController`](crate::ListenController)
//! rewritten as an actor, to measure what the model changes.
//!
//! One task owns the state, the two timers and the utterance flags; the
//! handle only sends messages on a bounded channel. There is no lock: the
//! controller's `order`, `state`, `timers` and `timeouts` mutexes are plain
//! fields of the task, and a timer's expiry is one more branch of its loop,
//! so it is serialized with every rearm by construction (AGENTS.md, « Serialize
//! a timer's expiry with every rearm »; JAR-224).
//!
//! What the prototype keeps: the transitions (`listen::transition::next`),
//! the publication order (`listen.state`, then `listen.woke`), telling the
//! voice before recording the state, the rule that a turn or speech holds the
//! automatic pause off. What it changes, and the ADR records: reads that
//! consume (`hears_final`) become requests with a reply; `state()` and
//! `hears_requests()` read a snapshot the task publishes; a call dropped
//! while queued is still applied (the lock version is cancel safe by not
//! recording); a bounded queue makes the sender wait when it is full. Every
//! input is acknowledged once applied (a « call », not a « cast »): without
//! it a read after an awaited input could not see the input's effect.

use std::sync::Arc;

use jarvis_protocol::{Event, ListenState, VoiceLink, WakeSource};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;

use crate::events::EventBus;
use crate::listen::ListenTimeouts;

/// Messages queued for the actor before a sender waits.
pub const QUEUE: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    Wake,
    Pause,
    Stop,
}

fn next(state: ListenState, request: Request) -> ListenState {
    match (state, request) {
        (_, Request::Wake) => ListenState::Active,
        (ListenState::Idle, Request::Pause) | (_, Request::Stop) => ListenState::Idle,
        (ListenState::Active | ListenState::Paused, Request::Pause) => ListenState::Paused,
    }
}

enum Msg {
    Apply(Request, Option<WakeSource>, oneshot::Sender<ListenState>),
    SpeechStart,
    HearsFinal(oneshot::Sender<bool>),
    /// An input that changes the timers, acknowledged once applied: the
    /// caller then reads its own write (`state`, `hears_requests`).
    Input(Input, oneshot::Sender<()>),
    SetTimeouts(ListenTimeouts),
}

#[derive(Debug, Clone, Copy)]
enum Input {
    Activity,
    TurnStarted,
    TurnEnded,
    TtsStarted,
    AnswerSpoken,
    Answered,
    CloseWindow,
}

/// What a caller may read without waiting for the actor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct View {
    state: ListenState,
    window_open: bool,
}

/// The handle: the same inputs as the controller's.
#[derive(Debug)]
pub struct ListenActor {
    tx: mpsc::Sender<Msg>,
    view: watch::Receiver<View>,
}

impl ListenActor {
    /// Starts the actor. Needs a tokio runtime (the controller's `new` does
    /// not; only its timers do).
    #[must_use]
    pub fn new(voice: Arc<dyn VoiceLink>, bus: EventBus, timeouts: ListenTimeouts) -> Arc<Self> {
        let (tx, rx) = mpsc::channel(QUEUE);
        let initial = View {
            state: ListenState::Idle,
            window_open: false,
        };
        let (view_tx, view) = watch::channel(initial);
        let actor = Actor {
            voice,
            bus,
            timeouts,
            state: ListenState::Idle,
            window: None,
            auto_pause: None,
            utterance_in_window: false,
            turn_running: false,
            speaking: false,
            view: view_tx,
        };
        tokio::spawn(actor.run(rx));
        Arc::new(Self { tx, view })
    }

    async fn send(&self, msg: Msg) {
        // A full queue makes the caller wait; a closed one means the actor is
        // gone (the runtime stopped): nothing to tell.
        let _ = self.tx.send(msg).await;
    }

    async fn ask<T>(&self, make: impl FnOnce(oneshot::Sender<T>) -> Msg, gone: T) -> T {
        let (reply, answer) = oneshot::channel();
        self.send(make(reply)).await;
        answer.await.unwrap_or(gone)
    }

    async fn input(&self, input: Input) {
        self.ask(|r| Msg::Input(input, r), ()).await;
    }

    /// New timers, for the next window or pause armed.
    pub fn set_timeouts(&self, timeouts: ListenTimeouts) {
        let _ = self.tx.try_send(Msg::SetTimeouts(timeouts));
    }

    /// The current state, as last published by the actor.
    #[must_use]
    pub fn state(&self) -> ListenState {
        self.view.borrow().state
    }

    /// Whether a request is heard without the wake word now.
    #[must_use]
    pub fn hears_requests(&self) -> bool {
        let view = self.view.borrow();
        view.state == ListenState::Active && view.window_open
    }

    /// Wakes Jarvis.
    pub async fn wake(&self, source: WakeSource) -> ListenState {
        self.ask(|r| Msg::Apply(Request::Wake, Some(source), r), self.state())
            .await
    }

    /// Pauses.
    pub async fn pause(&self) -> ListenState {
        self.ask(|r| Msg::Apply(Request::Pause, None, r), self.state())
            .await
    }

    /// Stops listening.
    pub async fn stop(&self) -> ListenState {
        self.ask(|r| Msg::Apply(Request::Stop, None, r), self.state())
            .await
    }

    /// Speech started: fire and forget, so it never waits; `false` when the
    /// queue was full and the message was dropped.
    pub fn on_speech_start(&self) -> bool {
        self.tx.try_send(Msg::SpeechStart).is_ok()
    }

    /// Whether the transcript that just came is a request. A request with a
    /// reply: it consumes the utterance flag, which a snapshot cannot do.
    pub async fn hears_final(&self) -> bool {
        self.ask(Msg::HearsFinal, false).await
    }

    /// An exchange that is not a turn.
    pub async fn on_activity(&self) {
        self.input(Input::Activity).await;
    }

    /// A turn started.
    pub async fn on_turn_started(&self) {
        self.input(Input::TurnStarted).await;
    }

    /// A turn ended.
    pub async fn on_turn_ended(&self) {
        self.input(Input::TurnEnded).await;
    }

    /// Jarvis started speaking.
    pub async fn on_tts_started(&self) {
        self.input(Input::TtsStarted).await;
    }

    /// Jarvis finished speaking.
    pub async fn on_answer_spoken(&self) {
        self.input(Input::AnswerSpoken).await;
    }

    /// An answer came.
    pub async fn answered(&self) {
        self.input(Input::Answered).await;
    }

    /// Closes the listening window. Async here, where the controller's is
    /// not: it is acknowledged like the other inputs.
    pub async fn close_window(&self) {
        self.input(Input::CloseWindow).await;
    }
}

struct Actor {
    voice: Arc<dyn VoiceLink>,
    bus: EventBus,
    timeouts: ListenTimeouts,
    state: ListenState,
    window: Option<Instant>,
    auto_pause: Option<Instant>,
    utterance_in_window: bool,
    turn_running: bool,
    speaking: bool,
    view: watch::Sender<View>,
}

impl Actor {
    async fn run(mut self, mut rx: mpsc::Receiver<Msg>) {
        loop {
            let due = [self.window, self.auto_pause].into_iter().flatten().min();
            tokio::select! {
                msg = rx.recv() => match msg {
                    Some(msg) => self.handle(msg).await,
                    // Every handle dropped: the actor ends with its owner.
                    None => return,
                },
                () = async { tokio::time::sleep_until(due.unwrap_or_else(Instant::now)).await },
                    if due.is_some() => self.expire().await,
            }
            self.publish();
        }
    }

    fn publish(&self) {
        self.view.send_replace(View {
            state: self.state,
            window_open: self.window.is_some(),
        });
    }

    fn busy(&self) -> bool {
        self.turn_running || self.speaking
    }

    fn arm_auto_pause(&mut self) {
        self.auto_pause = if self.busy() {
            None
        } else {
            Some(Instant::now() + self.timeouts.auto_pause)
        };
    }

    fn answered(&mut self) {
        if self.state == ListenState::Active {
            self.arm_auto_pause();
            self.window = Some(Instant::now() + self.timeouts.follow_up);
        }
    }

    async fn expire(&mut self) {
        let now = Instant::now();
        if self.window.is_some_and(|at| at <= now) {
            self.window = None;
        }
        if self.auto_pause.is_some_and(|at| at <= now) {
            self.auto_pause = None;
            self.apply(Request::Pause).await;
        }
    }

    async fn apply(&mut self, request: Request) -> ListenState {
        let before = self.state;
        let after = next(before, request);
        if after != before {
            self.voice.set_listen_state(after).await;
            self.state = after;
            self.bus.publish(None, Event::ListenState { state: after });
        }
        if after != ListenState::Active {
            self.window = None;
            self.auto_pause = None;
            self.utterance_in_window = false;
        } else if request == Request::Wake {
            self.window = Some(Instant::now() + self.timeouts.idle);
            self.arm_auto_pause();
        }
        after
    }

    async fn handle(&mut self, msg: Msg) {
        match msg {
            Msg::Apply(request, source, reply) => {
                let state = self.apply(request).await;
                if let Some(source) = source {
                    self.bus.publish(None, Event::ListenWoke { source });
                    if source == WakeSource::WakeWord {
                        self.utterance_in_window = state == ListenState::Active;
                    }
                }
                let _ = reply.send(state);
            }
            Msg::SpeechStart => {
                self.utterance_in_window =
                    self.state == ListenState::Active && self.window.is_some();
            }
            Msg::HearsFinal(reply) => {
                let heard = self.window.is_some() || self.utterance_in_window;
                self.utterance_in_window = false;
                let _ = reply.send(self.state == ListenState::Active && heard);
            }
            Msg::Input(input, reply) => {
                match input {
                    Input::Activity => {
                        if self.state == ListenState::Active {
                            self.arm_auto_pause();
                        }
                    }
                    Input::TurnStarted => {
                        self.turn_running = true;
                        self.auto_pause = None;
                    }
                    Input::TurnEnded => {
                        self.turn_running = false;
                        self.answered();
                    }
                    Input::TtsStarted => {
                        self.speaking = true;
                        self.auto_pause = None;
                    }
                    Input::AnswerSpoken => {
                        self.speaking = false;
                        self.answered();
                    }
                    Input::Answered => self.answered(),
                    Input::CloseWindow => {
                        self.window = None;
                        self.utterance_in_window = false;
                    }
                }
                let _ = reply.send(());
            }
            Msg::SetTimeouts(timeouts) => self.timeouts = timeouts,
        }
    }
}
