//! JAR-224: an exchange and the automatic pause are applied one at a time
//! (the listening timers, JAR-107), on tokio's paused clock.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/time.rs"]
mod time;

use std::sync::Arc;

use jarvis_core::listen_actor::ListenActor;
use jarvis_core::{EventBus, ListenTimeouts, WakeSource};
use jarvis_protocol::mock::MockVoiceLink;
use jarvis_protocol::{
    AudioDevice, CoreSettings, Lang, ListenState, TurnId, VoiceError, VoiceEvent, VoiceLevels,
    VoiceLink, VoiceMode,
};
use time::after;
use tokio::sync::{Notify, mpsc, watch};

/// The mock voice, whose `set_listen_state(Paused)` holds until the test
/// opens it: the test can then act while the automatic pause is applied.
#[derive(Default)]
struct HeldPauseVoice {
    inner: MockVoiceLink,
    told: Notify,
    release: Notify,
}

#[async_trait::async_trait]
impl VoiceLink for HeldPauseVoice {
    async fn speak(&self, text: String, turn_id: TurnId, lang: Lang) -> Result<(), VoiceError> {
        self.inner.speak(text, turn_id, lang).await
    }
    async fn end_turn(&self, turn_id: TurnId) {
        self.inner.end_turn(turn_id).await;
    }
    async fn stop(&self) {
        self.inner.stop().await;
    }
    async fn set_mode(&self, mode: VoiceMode) -> Result<(), VoiceError> {
        self.inner.set_mode(mode).await
    }
    async fn set_listen_state(&self, state: ListenState) {
        self.inner.set_listen_state(state).await;
        if state == ListenState::Paused {
            self.told.notify_one();
            self.release.notified().await;
        }
    }
    async fn push_to_talk(&self, pressed: bool) {
        self.inner.push_to_talk(pressed).await;
    }
    async fn configure(&self, settings: &CoreSettings) -> Result<(), VoiceError> {
        self.inner.configure(settings).await
    }
    async fn input_devices(&self) -> Vec<AudioDevice> {
        self.inner.input_devices().await
    }
    async fn voices(&self) -> Result<Vec<jarvis_protocol::VoiceInfo>, VoiceError> {
        self.inner.voices().await
    }
    async fn report_levels(&self, enabled: bool) {
        self.inner.report_levels(enabled).await;
    }
    fn levels(&self) -> watch::Receiver<VoiceLevels> {
        self.inner.levels()
    }
    fn take_events(&self) -> Option<mpsc::UnboundedReceiver<VoiceEvent>> {
        self.inner.take_events()
    }
}

/// JAR-224: an exchange that comes while the automatic pause is being
/// applied waits for it, instead of arming a follow-up window that the
/// pause's own `timers.clear` then drops.
#[tokio::test(start_paused = true)]
async fn an_exchange_while_the_pause_is_applied_waits_for_it() {
    let voice = Arc::new(HeldPauseVoice::default());
    let bus = EventBus::new();
    let listen = ListenActor::new(voice.clone(), bus, ListenTimeouts::default());
    assert_eq!(listen.wake(WakeSource::WakeWord).await, ListenState::Active);
    after(59_999).await;
    // The pause falls due, takes `order` and holds the voice inside it.
    after(2).await;
    voice.told.notified().await;
    assert_eq!(listen.state(), ListenState::Active, "still applying");
    assert!(!listen.hears_requests(), "the window long closed");

    // An exchange arrives here: it must wait for the pause, never arm a
    // window that the pause then clears.
    let exchange = tokio::spawn({
        let listen = Arc::clone(&listen);
        async move { listen.on_answer_spoken().await }
    });
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
    assert!(!exchange.is_finished(), "the exchange waited for the pause");
    assert!(!listen.hears_requests(), "no window armed under the pause");

    voice.release.notify_one();
    exchange.await.unwrap();
    assert_eq!(listen.state(), ListenState::Paused);
    assert_eq!(voice.inner.listen_state(), ListenState::Paused);
    assert!(!listen.hears_requests());
}
