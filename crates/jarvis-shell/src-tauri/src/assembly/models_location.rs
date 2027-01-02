//! The models folder for the first-launch journey: the folder in use, and a
//! choice of another one checked and recorded before any download (ADR-0243,
//! ADR-0243). Path derivation, symbolic link checks, overlap with the folder
//! in use and guarded folders go through [`jarvis_models::check_destination`];
//! the shell adds the first-launch requirements (existing folder, free space
//! for the catalogue and writability).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use jarvis_models::{CheckedDestination, CurrentFolder, DefaultFolder};
use jarvis_protocol::{
    ModelsFolderFailure, ModelsFolderPlace, ModelsFolderProblem, ModelsLocation, ModelsPath,
    SettingsStore, WantedModels,
};
use jarvis_storage::{ConfigStore, ModelsFolder};
use parking_lot::Mutex;

/// Where the models live over `config.toml` and the file system.
pub(super) struct ShellModelsLocation {
    store: Arc<ConfigStore>,
    /// The models a first launch downloads, and how each is recognized.
    manifest: jarvis_models::Manifest,
    default_models: DefaultFolder,
    forbidden: Vec<PathBuf>,
    /// The folder in use, kept here because a choice applies at the next start.
    current: Mutex<CurrentFolder>,
}

impl ShellModelsLocation {
    /// The models folder over `store`, for the models of `manifest`:
    /// `default_models` and `current` are the default and active models
    /// folders this start resolved, and `forbidden` holds the folders a
    /// chosen destination may not sit in (Jarvis's data and installation
    /// folders).
    pub(super) fn new(
        store: Arc<ConfigStore>,
        manifest: jarvis_models::Manifest,
        default_models: DefaultFolder,
        current: CurrentFolder,
        forbidden: Vec<PathBuf>,
    ) -> Self {
        Self {
            store,
            manifest,
            default_models,
            forbidden,
            current: Mutex::new(current),
        }
    }

    /// The folder, its disk's root and free space, and what it still misses.
    fn place(&self, path: &Path) -> ModelsFolderPlace {
        // A copy: the place is owned, the caller keeps its path.
        let disk = path
            .ancestors()
            .last()
            .map_or_else(|| path.to_path_buf(), Path::to_path_buf);
        ModelsFolderPlace {
            folder: path.to_string_lossy().into_owned(),
            disk: disk.to_string_lossy().into_owned(),
            free_bytes: jarvis_models::system_free_space(path),
            reserve_bytes: jarvis_models::RESERVE,
            missing: jarvis_models::catalogue::missing(&self.manifest, path),
        }
    }
}

impl ModelsLocation for ShellModelsLocation {
    fn status(&self) -> ModelsFolderPlace {
        // Not under the lock: reading the folder takes time.
        let current = self.current.lock().clone();
        self.place(current.path())
    }

    fn choose(
        &self,
        choice: &str,
        acceptable: &[WantedModels],
    ) -> Result<ModelsFolderPlace, ModelsFolderProblem> {
        let current = self.current.lock().clone();
        let checked = jarvis_models::check_destination(
            &current,
            &self.default_models,
            &self.forbidden,
            Some(choice),
        )
        .map_err(|error| match error.failure {
            ModelsFolderFailure::Protected => ModelsFolderProblem::OwnFolder,
            ModelsFolderFailure::ReadOnly => ModelsFolderProblem::NotWritable,
            _ => ModelsFolderProblem::Invalid,
        })?;
        // Normalised from components so a trailing separator never makes
        // `symlink_metadata` follow a link.
        let choice_path: PathBuf = Path::new(choice).components().collect();
        let metadata = std::fs::symlink_metadata(&choice_path)
            .map_err(|_not_found| ModelsFolderProblem::Invalid)?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(ModelsFolderProblem::Invalid);
        }
        let target = match checked {
            CheckedDestination::Default(_)
            | CheckedDestination::Current {
                is_default: true, ..
            } => {
                let destination = ModelsPath::parse(&self.default_models.path().to_string_lossy())
                    .map_err(|_invalid| ModelsFolderProblem::Invalid)?;
                self.store
                    .save_models_folder(None, &destination, None)
                    .map_err(|_error| ModelsFolderProblem::Unavailable)?;
                *self.current.lock() = CurrentFolder::new(self.default_models.path());
                return Ok(self.place(self.default_models.path()));
            }
            CheckedDestination::Current { destination, .. }
            | CheckedDestination::Chosen(destination) => destination,
        };
        // Before anything is created: a refused disk is left as it was.
        let place = ModelsFolderPlace {
            // The chosen folder's disk: the target may not exist yet.
            free_bytes: jarvis_models::system_free_space(&choice_path),
            ..self.place(target.path())
        };
        if !acceptable.iter().any(|wanted| place.has_room(wanted)) {
            return Err(ModelsFolderProblem::DiskFull);
        }
        let text = target.path().to_str().ok_or(ModelsFolderProblem::Invalid)?;
        let folder = ModelsFolder::parse(text).map_err(|_invalid| ModelsFolderProblem::Invalid)?;
        let destination =
            ModelsPath::parse(text).map_err(|_invalid| ModelsFolderProblem::Invalid)?;
        std::fs::create_dir_all(target.path())
            .map_err(|_error| ModelsFolderProblem::NotWritable)?;
        let probe = target.path().join(format!(
            ".jarvis-write-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos())
        ));
        let written = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&probe);
        match written {
            Ok(file) => {
                drop(file);
                let removed = std::fs::remove_file(&probe);
                if let Err(error) = removed {
                    tracing::debug!(%error, "the write test file was left in place");
                }
            }
            Err(_error) => return Err(ModelsFolderProblem::NotWritable),
        }
        self.store
            .save_models_folder(Some(&folder), &destination, None)
            .map_err(|_error| ModelsFolderProblem::Unavailable)?;
        *self.current.lock() = CurrentFolder::new(folder.path());
        Ok(self.place(folder.path()))
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::ModelProfileId;

    use super::{
        Arc, ConfigStore, CurrentFolder, DefaultFolder, ModelsFolderProblem, ModelsLocation, Path,
        PathBuf, ShellModelsLocation, WantedModels,
    };

    fn location(temp: &tempfile::TempDir) -> (ShellModelsLocation, Arc<ConfigStore>, PathBuf) {
        location_for(temp, jarvis_models::Manifest::bundled().unwrap())
    }

    fn location_for(
        temp: &tempfile::TempDir,
        manifest: jarvis_models::Manifest,
    ) -> (ShellModelsLocation, Arc<ConfigStore>, PathBuf) {
        let config = temp.path().join("Jarvis").join("config.toml");
        std::fs::create_dir_all(config.parent().expect("config folder")).unwrap();
        std::fs::write(&config, "").unwrap();
        let store = Arc::new(ConfigStore::new(&config));
        let data_root = config.parent().expect("data folder").to_path_buf();
        let default = DefaultFolder::new(data_root.join("models"));
        let current = CurrentFolder::new(default.path());
        (
            ShellModelsLocation::new(
                Arc::clone(&store),
                manifest,
                default,
                current,
                vec![data_root],
            ),
            store,
            config,
        )
    }

    #[test]
    fn a_choice_creates_jarvis_models_and_records_it() {
        let temp = tempfile::tempdir().unwrap();
        let (location, _store, config) = location(&temp);
        let picked = temp.path().join("disk");
        std::fs::create_dir_all(&picked).unwrap();

        let place = location
            .choose(picked.to_str().unwrap(), &[WantedModels::default()])
            .expect("the picked folder is accepted");

        assert!(Path::new(&place.folder).is_dir(), "{}", place.folder);
        let text = std::fs::read_to_string(config).unwrap();
        assert!(text.contains("modelsFolder = "), "{text}");
    }

    #[test]
    fn a_jarvis_models_folder_already_there_is_taken_as_it_is() {
        let temp = tempfile::tempdir().unwrap();
        let (location, _store, _config) = location(&temp);
        let models = temp.path().join("disk").join("Jarvis").join("models");
        std::fs::create_dir_all(&models).unwrap();

        for picked in [&models, &temp.path().join("disk").join("Jarvis")] {
            let place = location
                .choose(picked.to_str().unwrap(), &[WantedModels::default()])
                .unwrap();
            assert_eq!(Path::new(&place.folder), models, "{picked:?}");
        }
        assert!(!models.join("Jarvis").exists());
    }

    #[test]
    fn a_disk_too_small_is_refused_and_left_as_it_was() {
        let temp = tempfile::tempdir().unwrap();
        // The 8gb profile's two entries, larger than any disk.
        let entry = |id: &str| {
            format!(
                r#"
                [[models]]
                id = "{id}"
                description = "huge"
                license = "MIT"
                homepage = "https://example.com"
                [[models.files]]
                name = "{id}.gguf"
                url = "https://example.com/{id}.gguf"
                size = 4000000000000000000
                sha256 = "{:064}"
                "#,
                1
            )
        };
        let manifest = jarvis_models::Manifest::from_toml(&format!(
            "version = 1\n{}{}",
            entry("qwen3.5-9b-q4-k-m"),
            entry("qwen3.5-9b-mmproj")
        ))
        .unwrap();
        let (location, _store, _config) = location_for(&temp, manifest);
        let wanted = WantedModels {
            profile: Some(ModelProfileId::new("8gb")),
            ..WantedModels::default()
        };
        let picked = temp.path().join("disk");
        std::fs::create_dir_all(&picked).unwrap();

        assert_eq!(
            location.choose(picked.to_str().unwrap(), &[wanted]),
            Err(ModelsFolderProblem::DiskFull)
        );
        assert!(!picked.join("Jarvis").exists());
    }

    #[test]
    fn choosing_the_default_folder_clears_the_key() {
        let temp = tempfile::tempdir().unwrap();
        let (location, _store, config) = location(&temp);
        let picked = temp.path().join("disk");
        std::fs::create_dir_all(&picked).unwrap();
        location
            .choose(picked.to_str().unwrap(), &[WantedModels::default()])
            .unwrap();

        // The data folder's parent, named neither Jarvis nor anything else:
        // its `Jarvis/models` is the default models folder.
        let place = location
            .choose(temp.path().to_str().unwrap(), &[WantedModels::default()])
            .expect("the default is accepted");

        assert_eq!(
            Path::new(&place.folder),
            temp.path().join("Jarvis").join("models")
        );
        let text = std::fs::read_to_string(config).unwrap();
        assert!(!text.contains("modelsFolder"), "{text}");
    }

    #[test]
    fn a_folder_inside_jarvis_or_current_models_folder_is_refused() {
        let temp = tempfile::tempdir().unwrap();
        let (location, _store, _config) = location(&temp);
        let inside = temp.path().join("Jarvis").join("other");
        std::fs::create_dir_all(&inside).unwrap();

        assert_eq!(
            location.choose(inside.to_str().unwrap(), &[WantedModels::default()]),
            Err(ModelsFolderProblem::OwnFolder)
        );

        let disk = temp.path().join("disk");
        std::fs::create_dir_all(&disk).unwrap();
        location
            .choose(disk.to_str().unwrap(), &[WantedModels::default()])
            .unwrap();
        let nested = disk.join("Jarvis").join("models").join("x");
        std::fs::create_dir_all(&nested).unwrap();

        assert_eq!(
            location.choose(nested.to_str().unwrap(), &[WantedModels::default()]),
            Err(ModelsFolderProblem::OwnFolder)
        );
    }
}
