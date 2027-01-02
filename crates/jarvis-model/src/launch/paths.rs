//! The model files a profile names: plain names inside the models folder.

use std::path::{Path, PathBuf};

use super::error::ProfileError;

/// Whether `name` is one name, not a path: no separator, no drive, not `.`
/// or `..`.
fn is_plain(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['/', '\\', ':'])
        && name != "."
        && name != ".."
        && Path::new(name).file_name().is_some_and(|file| file == name)
}

/// The folder of the model `id` in `models_dir`: `models_dir/id`, or
/// `models_dir` itself when there is no id.
pub(super) fn folder(models_dir: &Path, id: Option<&str>) -> Result<PathBuf, ProfileError> {
    match id {
        // A copy: the folder is returned owned.
        None => Ok(models_dir.to_owned()),
        Some(id) if is_plain(id) => Ok(models_dir.join(id)),
        Some(id) => Err(ProfileError::BadModelId(id.to_owned())),
    }
}

/// `models_dir/name`, once `name` is a plain file name and the file exists.
pub(super) fn model_file(models_dir: &Path, name: &str) -> Result<PathBuf, ProfileError> {
    if !is_plain(name) {
        return Err(ProfileError::BadFileName(name.to_owned()));
    }
    let path = models_dir.join(name);
    if path.is_file() {
        Ok(path)
    } else {
        Err(ProfileError::MissingFile(path))
    }
}

#[cfg(test)]
mod tests;
