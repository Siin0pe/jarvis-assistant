//! « Lecture de l'écran » (`CoreSettings::screen_reading`, ADR-0088): the
//! model server reads each image in the tokens the choice gives, from its
//! next launch. A change starts the active profile's server again, through
//! the restart a profile choice uses.

use std::sync::Arc;

use jarvis_protocol::{Event, ModelHealth, ScreenReading};
use tokio::sync::broadcast::error::RecvError;

use super::ProfileManager;
use crate::events::EventBus;

impl ProfileManager {
    /// Gives the server `reading`, the one the settings read at start
    /// hold, then follows `settings.changed` on `bus`: another reading
    /// starts the server again on the active profile. Runs until the bus
    /// closes; spawned inside the async runtime, before the model starts.
    pub fn follow_screen_reading(&self, bus: &EventBus, reading: ScreenReading) {
        self.inner.server.read_screens(reading);
        let mut events = bus.subscribe();
        let manager = self.clone();
        tokio::spawn(async move {
            let mut current = reading;
            loop {
                match events.recv().await {
                    Ok(envelope) => {
                        if let Event::SettingsChanged { settings } = envelope.event
                            && settings.screen_reading != current
                        {
                            current = settings.screen_reading;
                            manager.read_screens(current).await;
                        }
                    }
                    Err(RecvError::Lagged(missed)) => {
                        tracing::warn!(missed, "the screen reading missed events");
                    }
                    Err(RecvError::Closed) => return,
                }
            }
        });
    }

    /// Gives the server `reading` and starts it again on the active
    /// profile. A server that is not started reads it at its start: while
    /// Jarvis sleeps, before its model is installed, or stopped.
    pub(crate) async fn read_screens(&self, reading: ScreenReading) {
        self.inner.server.read_screens(reading);
        let active = self.inner.state.lock().active.clone();
        if self.inner.held(&active)
            || matches!(self.inner.server.health().await, ModelHealth::Stopped)
        {
            return;
        }
        let inner = Arc::clone(&self.inner);
        let name = active.name.clone();
        if self
            .spawn_switch(async move { inner.restart(active).await })
            .is_err()
        {
            // The running switch starts a server itself, with the reading
            // given before it launches.
            tracing::debug!(profile = %name, "no restart for the screen reading: a switch is running");
        }
    }
}
