//! Jarvis: replaces the port's `download.rs`. Jarvis downloads its models with `jarvis-models`
//! (`models.lock`, SHA-256), so this copy never reaches the network: a local path is used as it
//! is, and an `hf://` or `http(s)://` source is refused.

use anyhow::{Result, bail};
use std::path::PathBuf;

pub fn download_if_necessary(file_path: &str) -> Result<PathBuf> {
    if file_path.starts_with("hf://")
        || file_path.starts_with("http://")
        || file_path.starts_with("https://")
    {
        bail!("{file_path}: this copy reads local files only, give the downloaded file's path")
    }
    Ok(PathBuf::from(file_path))
}
