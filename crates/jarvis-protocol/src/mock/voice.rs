//! The mock voice chain: records what the core asks it, and emits events on
//! demand.

use std::collections::HashSet;

use async_trait::async_trait;
use parking_lot::Mutex;
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;

use super::outcomes;
use crate::ids::TurnId;
use crate::settings::{AudioDevice, CoreSettings};
use crate::traits::{VoiceError, VoiceLink};
use crate::voice::{Lang, ListenState, VoiceEvent, VoiceInfo, VoiceLevels, VoiceMode};

/// Records what the core asks the voice chain, and emits events on demand.
#[derive(Debug)]
pub struct MockVoiceLink {
    spoken: Mutex<Vec<(TurnId, String, Lang)>>,
    /// When true, `speak_while` holds cancellable sentences in `pending`
    /// instead of playing them at once, so tests can simulate a busy voice
    /// queue and verify stale announcements are dropped (ADR-0241).
    defer_cancellable: Mutex<bool>,
    pending: Mutex<Vec<(TurnId, String, Lang, CancellationToken)>>,
    refused: Mutex<Option<u32>>,
    /// While true, `speak` waits before it takes its sentence.
    held: watch::Sender<bool>,
    stops: Mutex<u32>,
    /// Turns silenced by [`VoiceLink::stop_turn`] until their [`VoiceLink::end_turn`].
    stopped_turns: Mutex<HashSet<TurnId>>,
    ended: Mutex<Vec<TurnId>>,
    started: Mutex<Vec<TurnId>>,
    settings: Mutex<Option<CoreSettings>>,
    levels: Mutex<bool>,
    level_sender: watch::Sender<VoiceLevels>,
    mode: Mutex<VoiceMode>,
    mode_refused: Mutex<bool>,
    listen: Mutex<ListenState>,
    ptt: Mutex<bool>,
    sender: mpsc::UnboundedSender<VoiceEvent>,
    receiver: Mutex<Option<mpsc::UnboundedReceiver<VoiceEvent>>>,
}

impl Default for MockVoiceLink {
    fn default() -> Self {
        #[expect(
            clippy::disallowed_methods,
            reason = "mirrors VoiceLink::take_events, unbounded on purpose (ADR-0241)"
        )]
        let (sender, receiver) = mpsc::unbounded_channel();
        Self {
            spoken: Mutex::default(),
            defer_cancellable: Mutex::default(),
            pending: Mutex::default(),
            refused: Mutex::default(),
            held: watch::Sender::new(false),
            stops: Mutex::default(),
            stopped_turns: Mutex::default(),
            ended: Mutex::default(),
            started: Mutex::default(),
            settings: Mutex::default(),
            levels: Mutex::default(),
            level_sender: watch::Sender::new(VoiceLevels::default()),
            mode: Mutex::new(VoiceMode::Listen),
            mode_refused: Mutex::default(),
            listen: Mutex::new(ListenState::Idle),
            ptt: Mutex::default(),
            sender,
            receiver: Mutex::new(Some(receiver)),
        }
    }
}

impl MockVoiceLink {
    /// Sends an event to the core, as the voice chain would. Returns
    /// whether the core still listens: a test may have dropped the receiver
    /// on purpose.
    pub fn emit(&self, event: VoiceEvent) -> bool {
        self.sender.send(event).is_ok()
    }

    /// Sentences spoken so far, with their turn and language.
    #[must_use]
    pub fn spoken(&self) -> Vec<(TurnId, String, Lang)> {
        self.spoken.lock().clone()
    }

    /// Holds `speak_while` sentences until [`flush_cancellable`](Self::flush_cancellable)
    /// runs, simulating a voice queue that has not reached them yet.
    pub fn defer_cancellable(&self) {
        *self.defer_cancellable.lock() = true;
    }

    /// Releases deferred `speak_while` sentences that are still relevant,
    /// dropping any whose token was cancelled in the meantime.
    pub fn flush_cancellable(&self) {
        let pending = std::mem::take(&mut *self.pending.lock());
        let mut spoken = self.spoken.lock();
        for (turn_id, text, lang, still_relevant) in pending {
            if !still_relevant.is_cancelled() {
                spoken.push((turn_id, text, lang));
            }
        }
    }

    /// Makes every `speak` fail, as a voice chain without a device would,
    /// and counts the refused sentences.
    pub fn refuse_speech(&self) {
        *self.refused.lock() = Some(0);
    }

    /// Sentences refused since [`refuse_speech`](Self::refuse_speech).
    #[must_use]
    pub fn refused(&self) -> u32 {
        self.refused.lock().unwrap_or(0)
    }

    /// Makes `speak` wait until [`release_speech`](Self::release_speech), as
    /// a sentence still on its way to the voice.
    pub fn hold_speech(&self) {
        self.held.send_replace(true);
    }

    /// Whether a sentence waits to be taken.
    #[must_use]
    pub fn speech_held(&self) -> bool {
        self.held.receiver_count() > 0
    }

    /// Takes the sentences held by [`hold_speech`](Self::hold_speech).
    pub fn release_speech(&self) {
        self.held.send_replace(false);
    }

    /// Settings last applied by the core.
    #[must_use]
    pub fn settings(&self) -> Option<CoreSettings> {
        self.settings.lock().clone()
    }

    /// Sets the sound levels, as the voice chain would.
    pub fn set_levels(&self, levels: VoiceLevels) {
        self.level_sender.send_replace(levels);
    }

    /// Whether sound levels are reported.
    #[must_use]
    pub fn levels_reported(&self) -> bool {
        *self.levels.lock()
    }

    /// The turns ended with `end_turn`, in order.
    #[must_use]
    pub fn ended(&self) -> Vec<TurnId> {
        self.ended.lock().clone()
    }

    /// The turns told with `turn_started`, in order.
    #[must_use]
    pub fn started(&self) -> Vec<TurnId> {
        self.started.lock().clone()
    }

    /// Number of `stop` calls.
    #[must_use]
    pub fn stops(&self) -> u32 {
        *self.stops.lock()
    }

    /// Makes every `set_mode` fail, or work again, as a voice chain whose
    /// device is lost would.
    pub fn refuse_modes(&self, refused: bool) {
        *self.mode_refused.lock() = refused;
    }

    /// Current microphone mode.
    #[must_use]
    pub fn mode(&self) -> VoiceMode {
        *self.mode.lock()
    }

    /// Listening state last set by the core.
    #[must_use]
    pub fn listen_state(&self) -> ListenState {
        *self.listen.lock()
    }

    /// Whether the push-to-talk key is held.
    #[must_use]
    pub fn ptt_pressed(&self) -> bool {
        *self.ptt.lock()
    }
}

#[async_trait]
impl VoiceLink for MockVoiceLink {
    async fn speak(&self, text: String, turn_id: TurnId, lang: Lang) -> Result<(), VoiceError> {
        if *self.held.borrow() {
            let mut held = self.held.subscribe();
            held.wait_for(|held| !held)
                .await
                .map_err(|error| VoiceError::Device(error.to_string()))?;
        }
        if let Some(refused) = self.refused.lock().as_mut() {
            *refused += 1;
            return Err(VoiceError::Device("the mock refuses to speak".to_owned()));
        }
        if self.stopped_turns.lock().contains(&turn_id) {
            return Ok(());
        }
        self.spoken.lock().push((turn_id, text, lang));
        Ok(())
    }

    async fn speak_while(
        &self,
        text: String,
        turn_id: TurnId,
        lang: Lang,
        still_relevant: CancellationToken,
    ) -> Result<(), VoiceError> {
        if let Some(refused) = self.refused.lock().as_mut() {
            *refused += 1;
            return Err(VoiceError::Device("the mock refuses to speak".to_owned()));
        }
        if still_relevant.is_cancelled() || self.stopped_turns.lock().contains(&turn_id) {
            return Ok(());
        }
        if *self.defer_cancellable.lock() {
            self.pending
                .lock()
                .push((turn_id, text, lang, still_relevant));
            return Ok(());
        }
        self.spoken.lock().push((turn_id, text, lang));
        Ok(())
    }

    async fn end_turn(&self, turn_id: TurnId) {
        self.stopped_turns.lock().remove(&turn_id);
        self.ended.lock().push(turn_id);
    }

    async fn turn_started(&self, turn_id: TurnId) {
        self.started.lock().push(turn_id);
    }

    async fn stop(&self) {
        *self.stops.lock() += 1;
    }

    async fn stop_turn(&self, turn_id: TurnId) {
        *self.stops.lock() += 1;
        self.stopped_turns.lock().insert(turn_id);
    }

    async fn set_mode(&self, mode: VoiceMode) -> Result<(), VoiceError> {
        if *self.mode_refused.lock() {
            return Err(VoiceError::Device("the mock refuses the mode".to_owned()));
        }
        *self.mode.lock() = mode;
        Ok(())
    }

    async fn set_listen_state(&self, state: ListenState) {
        *self.listen.lock() = state;
    }

    async fn push_to_talk(&self, pressed: bool, _press: u32) {
        *self.ptt.lock() = pressed;
    }

    async fn configure(&self, settings: &CoreSettings) -> Result<(), VoiceError> {
        *self.settings.lock() = Some(settings.clone());
        Ok(())
    }

    async fn input_devices(&self) -> Vec<AudioDevice> {
        vec![AudioDevice {
            id: "default".into(),
            name: "Microphone".into(),
            is_default: true,
            processed: false,
        }]
    }

    /// The demo's voices, [`outcomes::voices`].
    async fn voices(&self) -> Result<Vec<VoiceInfo>, VoiceError> {
        Ok(outcomes::voices())
    }

    async fn report_levels(&self, enabled: bool) {
        *self.levels.lock() = enabled;
    }

    fn levels(&self) -> watch::Receiver<VoiceLevels> {
        self.level_sender.subscribe()
    }

    fn take_events(&self) -> Option<mpsc::UnboundedReceiver<VoiceEvent>> {
        self.receiver.lock().take()
    }
}
