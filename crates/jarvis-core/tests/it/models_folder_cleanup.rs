//! The cleanup of the folder a move left does not hold the start, and keeps a
//! move from filling that folder meanwhile (ADR-0243).

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_core::{EventBus, ModelInstaller, ModelsFolderService};
use jarvis_protocol::mock::{MockModelStore, MockSettingsStore};
use jarvis_protocol::{
    Bytes, Command, CommandError, CommandOutcome, ModelsFolderCopy, ModelsFolderDestination,
    ModelsFolderError, ModelsFolderFailure, ModelsFolderInfo, ModelsFolderProgress,
    ModelsRelocation, PreviousModelsFolder,
};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

/// A cleanup that lasts until told, and a destination always refused as
/// [`ModelsFolderFailure::Current`].
struct SlowCleanup(Arc<Notify>);

#[async_trait]
impl ModelsRelocation for SlowCleanup {
    async fn info(&self) -> Result<ModelsFolderInfo, ModelsFolderError> {
        Ok(ModelsFolderInfo {
            folder: "models".to_owned(),
            size_bytes: Bytes::new(1),
            free_bytes: None,
            present: true,
            is_default: true,
        })
    }

    async fn check(&self, _chosen: Option<&str>) -> ModelsFolderDestination {
        ModelsFolderDestination {
            folder: "models".to_owned(),
            needed_bytes: Bytes::new(1),
            free_bytes: None,
            failure: Some(ModelsFolderFailure::Current),
        }
    }

    async fn copy(
        &self,
        _chosen: Option<&str>,
        _progress: Arc<dyn Fn(ModelsFolderProgress) + Send + Sync>,
        _cancel: CancellationToken,
    ) -> Result<ModelsFolderCopy, ModelsFolderError> {
        Ok(ModelsFolderCopy::Cancelled)
    }

    async fn cleanup(&self, _previous: &PreviousModelsFolder) -> Result<(), ModelsFolderError> {
        self.0.notified().await;
        Ok(())
    }
}

#[tokio::test]
async fn a_move_waits_for_the_cleanup_the_start_does_not() {
    let bus = EventBus::new();
    let release = Arc::new(Notify::new());
    let previous = std::env::temp_dir().join("Jarvis").join("models");
    let service = ModelsFolderService::new(
        bus.clone(),
        Arc::new(MockSettingsStore::new(true)),
        Arc::new(SlowCleanup(Arc::clone(&release))),
        Arc::new(ModelInstaller::new(
            bus,
            Arc::new(MockModelStore::installed()),
        )),
        vec![PreviousModelsFolder::parse(previous.to_str().unwrap()).unwrap()],
    );
    let refused = |failure| {
        Ok(CommandOutcome::Rejected {
            error: CommandError::ModelsFolderFailed { failure },
        })
    };
    let back = || Command::ModelsFolderMove { folder: None };

    let cleaning = service.start();
    assert_eq!(
        service.try_handle(back()).await,
        refused(ModelsFolderFailure::Busy)
    );

    release.notify_one();
    cleaning.await.unwrap();
    assert_eq!(
        service.try_handle(back()).await,
        refused(ModelsFolderFailure::Current)
    );
}
