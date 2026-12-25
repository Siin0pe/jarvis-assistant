//! The recognition model chosen in the settings (ADR-0100): the installer
//! lists the light model and the chosen one's second pass only, and a
//! change of the setting downloads the new one without a restart. With a
//! store that installs at once.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use jarvis_core::{EventBus, LanguageSelection, ModelInstaller, RecognitionChoice, SelectedModels};
use jarvis_protocol::{
    CoreSettings, Event, InstallOutcome, InstallPhase, InstallProgress, ModelPart, ModelStore,
    ModelStoreError, NeededModel, RecognitionModel,
};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

/// Installs at once, and records what it was asked to install.
#[derive(Default)]
struct Recorded(Mutex<Vec<String>>);

fn needed(id: &str, installed: bool) -> NeededModel {
    NeededModel {
        model_id: id.to_owned(),
        part: ModelPart::Listening,
        lang: None,
        size: jarvis_protocol::Bytes::new(1_000),
        installed,
    }
}

#[async_trait]
impl ModelStore for Recorded {
    async fn needed(&self) -> Result<Vec<NeededModel>, ModelStoreError> {
        let installed = self.0.lock().clone();
        Ok([
            ("silero", true),
            (RecognitionModel::Light.model_id(), true),
            (RecognitionModel::Medium.model_id(), false),
            (RecognitionModel::Heavy.model_id(), false),
        ]
        .into_iter()
        .map(|(id, ready)| needed(id, ready || installed.iter().any(|done| done == id)))
        .collect())
    }

    async fn install(
        &self,
        model_id: &str,
        _progress: &(dyn Fn(InstallProgress) + Send + Sync),
        _cancel: CancellationToken,
    ) -> Result<InstallOutcome, ModelStoreError> {
        self.0.lock().push(model_id.to_owned());
        Ok(InstallOutcome::Installed)
    }
}

/// Wants no language model.
struct NoLanguage;

impl LanguageSelection for NoLanguage {
    fn wanted(&self) -> HashSet<String> {
        HashSet::new()
    }
}

/// Waits until `installer` reports `ready` with `listed` models listed.
async fn ready(installer: &ModelInstaller, listed: usize) {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let state = installer.state();
            if state.phase == InstallPhase::Ready && state.items.len() == listed {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the installation did not end");
}

#[tokio::test]
async fn the_chosen_model_is_downloaded_when_the_setting_changes_and_no_other() {
    let bus = EventBus::new();
    let store = Arc::new(Recorded::default());
    let choice = Arc::new(RecognitionChoice::new(RecognitionModel::Light));
    let selected = SelectedModels::new(
        Arc::clone(&store) as Arc<dyn ModelStore>,
        Arc::new(NoLanguage),
    )
    .with_recognition(Arc::clone(&choice) as Arc<dyn jarvis_core::RecognitionSelection>);
    let installer = Arc::new(ModelInstaller::new(bus.clone(), Arc::new(selected)));
    Arc::clone(&choice).follow(&bus, Arc::clone(&installer));
    installer.start().await;
    // The speech detector and the light model, both installed.
    ready(&installer, 2).await;
    assert_eq!(store.0.lock().len(), 0);

    let settings = CoreSettings {
        recognition_model: RecognitionModel::Heavy,
        ..CoreSettings::default()
    };
    bus.publish(
        None,
        Event::SettingsChanged {
            settings: settings.clone(),
        },
    );
    ready(&installer, 3).await;
    assert_eq!(*store.0.lock(), [RecognitionModel::Heavy.model_id()]);

    // The same choice again downloads nothing more.
    bus.publish(None, Event::SettingsChanged { settings });
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(store.0.lock().len(), 1);
}
