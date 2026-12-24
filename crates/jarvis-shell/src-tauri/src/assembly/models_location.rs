//! The models folder for the first-launch journey: the folder in use, and a
//! choice of another one checked and recorded before any download (ADR-0128,
//! ADR-0129).

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use caseless::Caseless;
use jarvis_protocol::{
    ModelsFolderPlace, ModelsFolderProblem, ModelsLocation, ModelsPath, SettingsStore, WantedModels,
};
use jarvis_storage::{ConfigStore, ModelsFolder};
use parking_lot::Mutex;
use soft_canonicalize::soft_canonicalize;
use unicode_normalization::UnicodeNormalization;

/// Where the models live over `config.toml` and the file system.
pub(super) struct ShellModelsLocation {
    store: Arc<ConfigStore>,
    /// The models a first launch downloads, and how each is recognized.
    manifest: jarvis_models::Manifest,
    data_root: PathBuf,
    default_models: PathBuf,
    installation: Vec<PathBuf>,
    /// The folder in use, kept here because a choice applies at the next start.
    current: Mutex<PathBuf>,
}

impl ShellModelsLocation {
    /// The models folder over `store`, for the models of `manifest`:
    /// `data_root` and `current` are the data folder and the models folder
    /// this start resolved, and a models folder may not sit in one of the
    /// `installation` folders.
    pub(super) fn new(
        store: Arc<ConfigStore>,
        manifest: jarvis_models::Manifest,
        data_root: PathBuf,
        current: PathBuf,
        installation: Vec<PathBuf>,
    ) -> Self {
        Self {
            store,
            manifest,
            default_models: data_root.join("models"),
            data_root,
            installation,
            current: Mutex::new(current),
        }
    }

    /// The folder, its disk's root and free space, and what it still misses.
    fn place(&self, path: &Path) -> ModelsFolderPlace {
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
        self.place(&current)
    }

    fn choose(
        &self,
        choice: &str,
        acceptable: &[WantedModels],
    ) -> Result<ModelsFolderPlace, ModelsFolderProblem> {
        let choice_path = PathBuf::from(choice);
        if choice.is_empty()
            || !choice_path.is_absolute()
            || choice_path
                .components()
                .any(|part| matches!(part, Component::ParentDir))
        {
            return Err(ModelsFolderProblem::Invalid);
        }
        let metadata = std::fs::symlink_metadata(&choice_path)
            .map_err(|_not_found| ModelsFolderProblem::Invalid)?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(ModelsFolderProblem::Invalid);
        }
        let choice_path =
            soft_canonicalize(&choice_path).map_err(|_error| ModelsFolderProblem::Invalid)?;
        let named = |path: &Path, name: &str| {
            path.file_name()
                .is_some_and(|last| last.eq_ignore_ascii_case(name))
        };
        // A models folder of an earlier installation is taken as it is: its
        // models are found again.
        let of_jarvis = choice_path
            .parent()
            .filter(|parent| named(&choice_path, "models") && named(parent, "Jarvis"))
            .map(Path::to_path_buf);
        let parent = if let Some(jarvis) = of_jarvis {
            jarvis
        } else if named(&choice_path, "Jarvis") {
            choice_path.clone()
        } else {
            choice_path.join("Jarvis")
        };
        if let Ok(metadata) = std::fs::symlink_metadata(&parent)
            && (metadata.file_type().is_symlink() || !metadata.is_dir())
        {
            return Err(ModelsFolderProblem::Invalid);
        }
        let target = parent.join("models");
        if let Ok(metadata) = std::fs::symlink_metadata(&target)
            && (metadata.file_type().is_symlink() || !metadata.is_dir())
        {
            return Err(ModelsFolderProblem::Invalid);
        }
        if same_path(&target, &self.default_models) {
            let destination = ModelsPath::parse(&self.default_models.to_string_lossy())
                .map_err(|_invalid| ModelsFolderProblem::Invalid)?;
            self.store
                .save_models_folder(None, &destination, None)
                .map_err(|_error| ModelsFolderProblem::Unavailable)?;
            (*self.current.lock()).clone_from(&self.default_models);
            return Ok(self.place(&self.default_models));
        }
        if within(&target, &self.data_root)
            || self
                .installation
                .iter()
                .any(|folder| within(&target, folder))
        {
            return Err(ModelsFolderProblem::OwnFolder);
        }
        // Before anything is created: a refused disk is left as it was.
        let place = ModelsFolderPlace {
            // The chosen folder's disk: the target may not exist yet.
            free_bytes: jarvis_models::system_free_space(&choice_path),
            ..self.place(&target)
        };
        if !acceptable.iter().any(|wanted| place.has_room(wanted)) {
            return Err(ModelsFolderProblem::DiskFull);
        }
        let text = target.to_str().ok_or(ModelsFolderProblem::Invalid)?;
        let folder = ModelsFolder::parse(text).map_err(|_invalid| ModelsFolderProblem::Invalid)?;
        let destination =
            ModelsPath::parse(text).map_err(|_invalid| ModelsFolderProblem::Invalid)?;
        std::fs::create_dir_all(&target).map_err(|_error| ModelsFolderProblem::NotWritable)?;
        let probe = target.join(format!(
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
        *self.current.lock() = folder.path().to_path_buf();
        Ok(self.place(folder.path()))
    }
}

/// `path` resolved where it exists, as the folder comparisons read it.
fn canonical(path: &Path) -> PathBuf {
    soft_canonicalize(path).unwrap_or_else(|_missing| path.to_path_buf())
}

/// The components of `path`, each in the canonical caseless form the
/// permission gate compares folder names with: `NFD(casefold(NFD(name)))`
/// (Unicode D145).
fn names(path: &Path) -> Vec<String> {
    path.components()
        .map(|part| fold(&part.as_os_str().to_string_lossy()))
        .collect()
}

/// `name` folded as the canonical caseless match compares it.
fn fold(name: &str) -> String {
    name.nfd().default_case_fold().nfd().collect()
}

/// Whether `path` and `other` name the same folder.
fn same_path(path: &Path, other: &Path) -> bool {
    names(&canonical(path)) == names(&canonical(other))
}

/// Whether `path` is `parent` or inside it.
fn within(path: &Path, parent: &Path) -> bool {
    names(&canonical(path)).starts_with(&names(&canonical(parent)))
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::ModelProfileId;

    use super::*;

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
        let current = data_root.join("models");
        (
            ShellModelsLocation::new(Arc::clone(&store), manifest, data_root, current, Vec::new()),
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
            assert!(same_path(Path::new(&place.folder), &models), "{picked:?}");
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
    fn a_folder_inside_jarvis_is_refused() {
        let temp = tempfile::tempdir().unwrap();
        let (location, _store, _config) = location(&temp);
        let inside = temp.path().join("Jarvis").join("other");
        std::fs::create_dir_all(&inside).unwrap();

        assert_eq!(
            location.choose(inside.to_str().unwrap(), &[WantedModels::default()]),
            Err(ModelsFolderProblem::OwnFolder)
        );
    }

    #[test]
    fn folder_comparisons_fold_case_and_accents() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        assert!(within(
            &root.join("Data").join("JARVIS").join("models"),
            &root.join("data").join("Jarvis")
        ));
        assert!(same_path(
            &root.join("Jarvis").join("models"),
            &root.join("JARVIS").join("MODELS")
        ));
        assert!(within(
            &root.join("Caf\u{e9}").join("Jarvis").join("models"),
            &root.join("CAFE\u{301}").join("Jarvis")
        ));
    }
}
