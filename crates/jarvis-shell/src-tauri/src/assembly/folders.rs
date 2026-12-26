//! The models folder service and the move gate it shares with the
//! installer, the profiles and the orchestrator (ADR-0128).

use std::path::PathBuf;
use std::sync::Arc;

use jarvis_core::{EventBus, ModelInstaller, ModelsFolderService, Orchestrator, ProfileManager};
use jarvis_models::{CurrentFolder, DefaultFolder, DiskModelsLocation};
use jarvis_protocol::{ModelsRelocation, PreviousModelsFolder, SettingsStore};
use jarvis_storage::{ConfigStore, DataDir};

/// The models folder service for `models_dir`, with its forbidden folders
/// (the data and installation folders), recording through `store` and
/// guarded against a move by the profiles and orchestrator.
#[expect(
    clippy::too_many_arguments,
    reason = "the wiring takes the services it connects"
)]
pub(super) fn models_folder(
    data: &DataDir,
    models_dir: PathBuf,
    forbidden: Vec<PathBuf>,
    bus: &EventBus,
    store: &Arc<ConfigStore>,
    installer: &Arc<ModelInstaller>,
    previous: Option<PreviousModelsFolder>,
    profiles: &Arc<ProfileManager>,
    orchestrator: &Arc<Orchestrator>,
) -> Arc<ModelsFolderService> {
    let location: Arc<dyn ModelsRelocation> = Arc::new(DiskModelsLocation::new(
        CurrentFolder::new(models_dir),
        DefaultFolder::new(data.default_models_dir()),
        forbidden,
    ));
    let service = Arc::new(ModelsFolderService::new(
        bus.clone(),
        Arc::clone(store) as Arc<dyn SettingsStore>,
        location,
        Arc::clone(installer),
        previous,
    ));
    let gate = service.gate();
    installer.guard_moves(Arc::clone(&gate));
    profiles.guard_moves(Arc::clone(&gate));
    orchestrator.guard_moves(gate);
    service
}
