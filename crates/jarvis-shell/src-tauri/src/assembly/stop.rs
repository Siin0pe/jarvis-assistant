//! Stopping Jarvis at the end of a run: the telemetry, the conversation, the
//! plugins, the model servers and the last writes.

use super::Jarvis;

impl Jarvis {
    /// At the end of Jarvis: stops the telemetry, closes the conversation (a running turn ends
    /// as interrupted, its partial answer kept), stops the plugins and the model servers,
    /// then waits for the last turns and settings to be recorded.
    pub async fn stop(&self) {
        // First: an install that ends from here on restarts nothing.
        self.updates.quitting();
        // Nothing is measured for a HUD that is gone.
        self.telemetry.set_visible(false).await;
        self.orchestrator.close_session().await;
        // Independent: the last writes need no model.
        let tool_search = async {
            match &self.tool_search {
                Some(tool_search) => tool_search.close().await,
                None => Ok(()),
            }
        };
        let (server, tool_search, (), (), (), (), ()) = tokio::join!(
            self.server.close(),
            tool_search,
            self.home.shutdown(),
            self.plugins.shutdown(),
            self.connections.shutdown(),
            self.sessions.flush(),
            self.orchestrator.flush_settings()
        );
        if let Err(err) = server {
            tracing::warn!(error = %err, "model server did not stop cleanly");
        }
        if let Err(err) = tool_search {
            tracing::warn!(error = %err, "the tools' search did not stop cleanly");
        }
        // Last: on Windows the installer takes over and ends Jarvis.
        self.updates.install_on_exit().await;
    }
}
