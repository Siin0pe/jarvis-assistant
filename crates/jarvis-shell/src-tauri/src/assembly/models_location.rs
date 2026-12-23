//! The models folder for the first-launch journey: the folder in use, and a
//! choice of another one checked and recorded before any download (ADR-0128,
//! ADR-0129).

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use jarvis_protocol::{ModelsFolderPlace, ModelsFolderProblem, ModelsLocation};
use jarvis_storage::{ConfigStore, ModelsFolder};
use parking_lot::Mutex;
use soft_canonicalize::soft_canonicalize;

/// Where the models live over `config.toml` and the file system.
pub(super) struct ShellModelsLocation {
    store: Arc<ConfigStore>,
    data_root: PathBuf,
    default_models: PathBuf,
    installation: Vec<PathBuf>,
    /// The folder in use, kept here because a choice applies at the next start.
    current: Mutex<PathBuf>,
}

impl ShellModelsLocation {
    /// The models folder over `store`, with `data_root` and `current` the
    /// data folder and the models folder this start resolved, and the
    /// `installation` folders a models folder may not sit in.
    pub(super) fn new(
        store: Arc<ConfigStore>,
        data_root: PathBuf,
        current: PathBuf,
        installation: Vec<PathBuf>,
    ) -> Self {
        Self {
            store,
            default_models: data_root.join("models"),
            data_root,
            installation,
            current: Mutex::new(current),
        }
    }

    /// The folder and its disk's root and free space.
    fn place(path: &Path) -> ModelsFolderPlace {
        let disk = path
            .ancestors()
            .last()
            .map_or_else(|| path.to_path_buf(), Path::to_path_buf);
        ModelsFolderPlace {
            folder: path.to_string_lossy().into_owned(),
            disk: disk.to_string_lossy().into_owned(),
            free_bytes: jarvis_models::system_free_space(path),
        }
    }
}

impl ModelsLocation for ShellModelsLocation {
    fn status(&self) -> ModelsFolderPlace {
        let current = self.current.lock();
        Self::place(current.as_path())
    }

    fn choose(
        &self,
        choice: &str,
        needed_bytes: u64,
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
        let named_jarvis = choice_path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case("jarvis"));
        let parent = if named_jarvis {
            choice_path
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
            self.store
                .save_models_folder(None)
                .map_err(|_error| ModelsFolderProblem::Unavailable)?;
            (*self.current.lock()).clone_from(&self.default_models);
            return Ok(Self::place(&self.default_models));
        }
        if within(&target, &self.data_root)
            || self
                .installation
                .iter()
                .any(|folder| within(&target, folder))
        {
            return Err(ModelsFolderProblem::OwnFolder);
        }
        let text = target.to_str().ok_or(ModelsFolderProblem::Invalid)?;
        let folder = ModelsFolder::parse(text).map_err(|_invalid| ModelsFolderProblem::Invalid)?;
        std::fs::create_dir_all(&target).map_err(|_error| ModelsFolderProblem::NotWritable)?;
        let probe = target.join(format!(
            ".jarvis-write-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, std::time::Duration::as_nanos)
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
        if let Some(free) = jarvis_models::system_free_space(&target)
            && free < needed_bytes.saturating_add(jarvis_models::RESERVE)
        {
            return Err(ModelsFolderProblem::DiskFull);
        }
        self.store
            .save_models_folder(Some(&folder))
            .map_err(|_error| ModelsFolderProblem::Unavailable)?;
        *self.current.lock() = folder.path().to_path_buf();
        Ok(Self::place(folder.path()))
    }
}

/// `path` in the canonical caseless form used for the folder comparisons:
/// follows links and folds case, as the permission gate compares folders.
fn folded(path: &Path) -> String {
    soft_canonicalize(path)
        .unwrap_or_else(|_missing| path.to_path_buf())
        .to_string_lossy()
        .to_lowercase()
}

/// Whether `path` and `other` name the same folder.
fn same_path(path: &Path, other: &Path) -> bool {
    soft_canonicalize(path).unwrap_or_else(|_missing| path.to_path_buf())
        == soft_canonicalize(other).unwrap_or_else(|_missing| other.to_path_buf())
}

/// Whether `path` is `parent` or inside it.
fn within(path: &Path, parent: &Path) -> bool {
    let child = folded(path);
    let parent = folded(parent);
    let boundary = if parent.ends_with(std::path::MAIN_SEPARATOR) {
        parent.clone()
    } else {
        format!("{parent}{}", std::path::MAIN_SEPARATOR)
    };
    child == parent || child.starts_with(&boundary)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn location(temp: &tempfile::TempDir) -> (ShellModelsLocation, Arc<ConfigStore>, PathBuf) {
        let config = temp.path().join("Jarvis").join("config.toml");
        std::fs::create_dir_all(config.parent().expect("config folder")).unwrap();
        std::fs::write(&config, "").unwrap();
        let store = Arc::new(ConfigStore::new(&config));
        let data_root = config.parent().expect("data folder").to_path_buf();
        let current = data_root.join("models");
        (
            ShellModelsLocation::new(Arc::clone(&store), data_root, current, Vec::new()),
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
            .choose(picked.to_str().unwrap(), 0)
            .expect("the picked folder is accepted");

        assert!(Path::new(&place.folder).is_dir(), "{}", place.folder);
        let text = std::fs::read_to_string(config).unwrap();
        assert!(text.contains("modelsFolder = "), "{text}");
    }

    #[test]
    fn choosing_the_default_folder_clears_the_key() {
        let temp = tempfile::tempdir().unwrap();
        let (location, _store, config) = location(&temp);
        let picked = temp.path().join("disk");
        std::fs::create_dir_all(&picked).unwrap();
        location.choose(picked.to_str().unwrap(), 0).unwrap();

        // The data folder's parent, named neither Jarvis nor anything else:
        // its `Jarvis/models` is the default models folder.
        let place = location
            .choose(temp.path().to_str().unwrap(), 0)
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
            location.choose(inside.to_str().unwrap(), 0),
            Err(ModelsFolderProblem::OwnFolder)
        );
    }
}
