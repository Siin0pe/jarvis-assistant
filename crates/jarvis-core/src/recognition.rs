//! The speech recognition model chosen in the settings (ADR-0100): the
//! installer lists it beside the light one, and a change of the setting
//! downloads it at once, without a restart. The voice loads it once it is
//! installed (`VoiceLink::configure`, then the installer's
//! [`ListeningReady`](crate::ListeningReady) hook).

use std::sync::Arc;

use jarvis_protocol::{Event, RecognitionModel};
use parking_lot::Mutex;
use tokio::sync::broadcast::error::RecvError;

use crate::events::EventBus;
use crate::model_install::ModelInstaller;
use crate::selected_models::RecognitionSelection;

/// The recognition model the settings in force choose.
#[derive(Debug)]
pub struct RecognitionChoice(Mutex<RecognitionModel>);

impl RecognitionChoice {
    /// The choice `model`, read from the settings at start.
    #[must_use]
    pub fn new(model: RecognitionModel) -> Self {
        Self(Mutex::new(model))
    }

    /// Records `model`; whether it changed the choice.
    fn set(&self, model: RecognitionModel) -> bool {
        let mut chosen = self.0.lock();
        let changed = *chosen != model;
        *chosen = model;
        changed
    }

    /// Follows `settings.changed` on `bus`: a new recognition model is
    /// recorded, and `installer` downloads it, leaving the download of the
    /// model it replaces. Runs until the bus closes; spawned
    /// inside the async runtime, as the journey's own follower.
    pub fn follow(self: Arc<Self>, bus: &EventBus, installer: Arc<ModelInstaller>) {
        let mut events = bus.subscribe();
        tokio::spawn(async move {
            loop {
                match events.recv().await {
                    Ok(envelope) => {
                        if let Event::SettingsChanged { settings } = envelope.event
                            && self.set(settings.recognition_model)
                        {
                            installer.reselect().await;
                        }
                    }
                    Err(RecvError::Lagged(missed)) => {
                        tracing::warn!(missed, "the recognition choice missed events");
                    }
                    Err(RecvError::Closed) => return,
                }
            }
        });
    }
}

impl RecognitionSelection for RecognitionChoice {
    fn recognition(&self) -> RecognitionModel {
        *self.0.lock()
    }
}

#[cfg(test)]
mod tests {
    use super::{RecognitionChoice, RecognitionModel, RecognitionSelection};

    #[test]
    fn only_another_model_is_a_change() {
        let choice = RecognitionChoice::new(RecognitionModel::Light);
        assert!(!choice.set(RecognitionModel::Light));
        assert!(choice.set(RecognitionModel::Heavy));
        assert_eq!(choice.recognition(), RecognitionModel::Heavy);
    }
}
