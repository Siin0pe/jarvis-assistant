//! What the installer's commands and its run share: the installation as
//! last published, the token of the run that may change it, and the run's
//! task.

use std::sync::{Arc, OnceLock};

use jarvis_protocol::{Event, ModelInstall, ModelStore};
use parking_lot::Mutex;
use tokio::task::JoinHandle;
use tokio_util::sync::{CancellationToken, DropGuard};

use super::ready::{ListeningReady, ModelReady, voice_ready};
use crate::events::EventBus;

pub(super) struct Shared {
    pub(super) bus: EventBus,
    pub(super) store: Arc<dyn ModelStore>,
    /// Told when a language model or a vision projector became ready; set
    /// once, at assembly.
    pub(super) ready: OnceLock<Arc<dyn ModelReady>>,
    /// Told when the last listening model became ready; set once, at
    /// assembly.
    pub(super) listening: OnceLock<Arc<dyn ListeningReady>>,
    /// Whether every model of the voice is installed, as last published
    /// ([`voice_ready`]).
    pub(super) voice: tokio::sync::watch::Sender<bool>,
    /// The installation as last published, with the token of the run that
    /// may change it. Each change is published under this lock, so the
    /// events leave in the order of the changes.
    pub(super) state: Mutex<State>,
}

pub(super) struct State {
    pub(super) install: ModelInstall,
    /// The token of the run under way; `None` when none runs. A pause
    /// cancels it under this lock: no change of that run is published
    /// afterwards.
    pub(super) running: Option<CancellationToken>,
}

/// A run: its task, and the guard that stops it when the installer drops.
pub(super) struct Run {
    pub(super) task: JoinHandle<()>,
    pub(super) _stop: DropGuard,
}

impl Shared {
    pub(super) fn publish(&self, install: &ModelInstall) {
        self.voice.send_replace(voice_ready(install));
        self.bus.publish(
            None,
            Event::ModelsState {
                // A copy: the event owns it, the installer keeps changing its own.
                install: install.clone(),
            },
        );
    }

    /// Changes the installation and publishes it, unless `token`'s run was
    /// paused meanwhile (checked under the lock the pause takes).
    pub(super) fn update(
        &self,
        token: &CancellationToken,
        change: impl FnOnce(&mut ModelInstall),
    ) -> bool {
        let mut state = self.state.lock();
        if token.is_cancelled() {
            return false;
        }
        self.apply(&mut state.install, change);
        true
    }

    /// Changes `install`, sums its bytes again and publishes it; called
    /// under the state's lock.
    pub(super) fn apply(&self, install: &mut ModelInstall, change: impl FnOnce(&mut ModelInstall)) {
        change(install);
        install.recount();
        self.publish(install);
    }
}
