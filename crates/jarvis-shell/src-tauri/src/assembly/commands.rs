//! `Jarvis::handle`: the one place a command from the shell reaches the
//! core's services, in their order.

use jarvis_protocol::{Command, CommandOutcome};

use super::Jarvis;
use crate::routing::try_route;

impl Jarvis {
    /// Handles `command` if a service of the core owns it, in this order:
    /// `status` and `notice.dismiss`, then the orchestrator's commands (the
    /// settings, the microphones and the theme among them), then
    /// the permission gate's (`permission.*`), then `hud.visibility`, then
    /// `modelsFolder.*`, then `models.download` and `models.pause`, then
    /// `update.check` and `update.install`, then `plugin.*`, then
    /// `connection.*`; otherwise gives it back, for the shell's own services
    /// (the shortcuts).
    ///
    /// # Errors
    ///
    /// The command itself, when no service of the core handles it.
    pub async fn handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        try_route(
            &[
                &self.status,
                self.orchestrator.as_ref(),
                &self.permissions,
                &self.telemetry,
                self.models_folder.as_ref(),
                self.models.as_ref(),
                self.onboarding.as_ref(),
                &self.updates,
                &self.plugins,
                &self.connections,
                self.search.as_ref(),
            ],
            command,
        )
        .await
    }
}
