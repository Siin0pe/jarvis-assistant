//! A first launch's preselection (ADR-0114): the recognition model the
//! journey recommends for the processor goes into the settings as a change
//! of the user's would, so it is recorded and downloaded with the journey's
//! other models.

use jarvis_protocol::{CommandOutcome, RecognitionModel};

use super::Orchestrator;

impl Orchestrator {
    /// Sets the recognition model to `model` through `settings.update`,
    /// unless the settings already hold it.
    pub async fn preselect_recognition(&self, model: RecognitionModel) -> CommandOutcome {
        let mut settings = self.settings();
        if settings.recognition_model == model {
            return CommandOutcome::Accepted;
        }
        settings.recognition_model = model;
        self.update_settings(settings).await
    }
}
