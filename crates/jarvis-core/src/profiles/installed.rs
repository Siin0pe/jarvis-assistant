//! A language model just installed: the profile that names it starts.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use jarvis_protocol::ModelPart;

use super::ProfileManager;
use crate::model_install::ModelReady;

/// The active profile starts its server again when the language model it
/// names has just been installed (ADR-0071): the server could not
/// start before (its file was not there), or runs on the file that the
/// install replaced.
impl ModelReady for ProfileManager {
    fn ready(&self, model_id: &str, _part: ModelPart, ready: &[String]) {
        // Asleep, the start of Jarvis loads the model.
        if self.inner.asleep.load(Ordering::Acquire) {
            return;
        }
        let profile = self.inner.state.lock().active.clone();
        let Some((language_id, mmproj_id)) = profile.origin.catalogue_ids() else {
            return;
        };
        let named = [Some(language_id), mmproj_id];
        if !named.contains(&Some(model_id)) {
            return;
        }
        // A model and its projector installed apart: the start waits for
        // the second, which it would fail on.
        if !named
            .into_iter()
            .flatten()
            .all(|id| ready.iter().any(|known| known == id))
        {
            return;
        }
        let inner = Arc::clone(&self.inner);
        let restarting = profile.clone();
        if self
            .spawn_switch(async move { inner.restart(restarting).await })
            .is_err()
        {
            // A switch is under way: it starts a server itself.
            tracing::debug!(profile = %profile.name, model = model_id, "no restart: a switch is running");
        }
    }
}
