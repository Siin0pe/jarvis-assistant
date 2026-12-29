//! Errors of the microphone capture, and the `voice.health` each one is.

use jarvis_protocol::VoiceHealth;

/// Errors of the capture. [`CaptureError::health`] gives the `voice.health`
/// each one is reported as.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum CaptureError {
    /// The system has no microphone.
    #[error("no microphone")]
    NoDevice,
    /// No microphone has the configured id (unplugged since it was chosen).
    #[error("no microphone with id {id}")]
    DeviceNotFound {
        /// The configured id.
        id: String,
    },
    /// The microphone stopped while capturing: unplugged, disabled, or its
    /// access withdrawn.
    #[error("microphone lost: {reason}")]
    DeviceLost {
        /// What the audio system said.
        reason: String,
    },
    /// The stream must be opened again, the microphone may well still be
    /// there: the system default changed under a capture that follows it.
    #[error("microphone stream interrupted: {reason}")]
    Interrupted {
        /// What the audio system said.
        reason: String,
    },
    /// The audio system refused the request, or stopped the stream.
    #[error("audio system: {reason}")]
    Backend {
        /// What went wrong.
        reason: String,
    },
    /// The settings cannot work.
    #[error("invalid capture settings: {reason}")]
    InvalidSettings {
        /// Which setting, and why.
        reason: String,
    },
}

impl CaptureError {
    /// How the voice chain reports this error (`voice.health`): a missing or
    /// lost microphone is [`VoiceHealth::NoDevice`], so typed requests keep
    /// working; anything else is [`VoiceHealth::Failed`], and the voice chain
    /// is started again (an interrupted stream reopens that way).
    #[must_use]
    pub fn health(&self) -> VoiceHealth {
        match self {
            Self::NoDevice | Self::DeviceNotFound { .. } | Self::DeviceLost { .. } => {
                VoiceHealth::NoDevice
            }
            Self::Interrupted { .. } | Self::Backend { .. } | Self::InvalidSettings { .. } => {
                VoiceHealth::Failed {
                    reason: self.to_string(),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CaptureError, VoiceHealth};

    #[test]
    fn a_missing_microphone_is_no_device_and_a_failure_is_failed() {
        for error in [
            CaptureError::NoDevice,
            CaptureError::DeviceNotFound {
                id: "alsa:hw:9".into(),
            },
            CaptureError::DeviceLost {
                reason: "unplugged".into(),
            },
        ] {
            assert_eq!(error.health(), VoiceHealth::NoDevice, "{error}");
        }
        assert_eq!(
            CaptureError::Backend {
                reason: "busy".into()
            }
            .health(),
            VoiceHealth::Failed {
                reason: "audio system: busy".into()
            }
        );
    }

    #[test]
    fn an_interrupted_stream_is_restarted_not_missing() {
        let error = CaptureError::Interrupted {
            reason: "default changed".into(),
        };
        assert!(matches!(error.health(), VoiceHealth::Failed { .. }));
    }
}
