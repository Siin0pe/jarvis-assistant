//! The build's plugins on disk (spec §6.4): one folder per plugin, holding
//! its `jarvis-plugin.toml`, its skills and its icon. Read here once at start and given
//! to the core, which reads no file (ADR-0235).
//!
//! A manifest says what the permission gate knows about each tool, so it is
//! untrusted input: parsed with the protocol's checks, and every file read
//! must resolve inside its plugin's own folder. A plugin that fails any of
//! this is refused whole; the others are still read. The icon alone is left
//! out and its plugin kept (ADR-0237). A folder that holds no manifest at all
//! is no plugin: it is set aside, not refused.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::Path;

use jarvis_protocol::{PluginId, PluginManifest, SkillDoc};

use crate::confined::inside;
use crate::error::{Result, StorageError};
use crate::skills;

/// A plugin's manifest file, in its folder.
pub const MANIFEST_FILE: &str = "jarvis-plugin.toml";

/// The most bytes of a plugin's icon, the bound of a catalogue file
/// (`CATALOGUE_MAX_BYTES`).
pub const ICON_MAX_BYTES: u64 = 32 * 1024;

/// A plugin as read from its folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginFolder {
    /// The folder's name.
    pub folder: String,
    /// Its manifest, parsed and valid.
    pub manifest: PluginManifest,
    /// Its skills, empty when the manifest names no `skills` folder.
    pub skills: Vec<SkillDoc>,
    /// The text of its icon's file, `None` when it names none or the file
    /// cannot be used: the plugin is accepted all the same.
    pub icon_svg: Option<String>,
}

/// A folder that holds no plugin Jarvis accepts.
#[derive(Debug)]
pub struct RefusedFolder {
    /// The folder's name.
    pub folder: String,
    /// Why.
    pub error: StorageError,
}

/// What [`read`] found in the plugins' folder.
#[derive(Debug, Default)]
pub struct Plugins {
    /// The plugins accepted, sorted by folder name.
    pub plugins: Vec<PluginFolder>,
    /// The folders refused, sorted by folder name.
    pub refused: Vec<RefusedFolder>,
    /// The folders holding no manifest, sorted by folder name: no plugin,
    /// so nothing to load and nothing to refuse.
    pub without_manifest: Vec<String>,
}

/// Reads every plugin folder of `root`; files beside them are left out. A
/// missing `root` holds no plugin. Two folders declaring one id are both
/// refused: neither can be told from an impostor. Blocking file I/O: an
/// async caller runs it on a blocking thread.
///
/// # Errors
///
/// [`StorageError::Io`] when `root` exists but cannot be listed.
pub fn read(root: &Path) -> Result<Plugins> {
    let root = match fs::canonicalize(root) {
        Ok(root) => root,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Plugins::default()),
        Err(source) => return Err(StorageError::io(root, source)),
    };
    let mut folders = Vec::new();
    for entry in fs::read_dir(&root).map_err(|source| StorageError::io(&root, source))? {
        let entry = entry.map_err(|source| StorageError::io(&root, source))?;
        let path = entry.path();
        let kind = entry
            .file_type()
            .map_err(|source| StorageError::io(&path, source))?;
        // A link that leads nowhere is refused with its reason, not left out.
        if kind.is_dir() || (kind.is_symlink() && !path.is_file()) {
            folders.push((entry.file_name().to_string_lossy().into_owned(), path));
        }
    }
    folders.sort();

    let mut found = Plugins::default();
    for (folder, path) in folders {
        match read_one(&root, &folder, &path) {
            Ok(Some(plugin)) => found.plugins.push(plugin),
            Ok(None) => found.without_manifest.push(folder),
            Err(error) => found.refused.push(RefusedFolder { folder, error }),
        }
    }
    refuse_shared_ids(&mut found);
    Ok(found)
}

/// The plugin of `dir`, a folder of `root`; `None` when `dir` holds no
/// manifest at all. A manifest that is a link, even one leading nowhere, is
/// there: it is checked, and refused when it leads out of `dir`.
fn read_one(root: &Path, folder: &str, dir: &Path) -> Result<Option<PluginFolder>> {
    // A link would let a folder of the build point anywhere.
    let dir = inside(root, dir)?;
    let file = dir.join(MANIFEST_FILE);
    if matches!(fs::symlink_metadata(&file), Err(err) if err.kind() == io::ErrorKind::NotFound) {
        return Ok(None);
    }
    let file = inside(&dir, &file)?;
    let text = fs::read_to_string(&file).map_err(|source| StorageError::io(&file, source))?;
    let manifest = PluginManifest::from_toml(&text).map_err(|source| StorageError::Manifest {
        path: file,
        source: Box::new(source),
    })?;
    let skills = match manifest.engine.as_ref().and_then(|e| e.skills.as_ref()) {
        Some(relative) => skills::read_within(&dir, &inside(&dir, &dir.join(relative))?)?,
        None => Vec::new(),
    };
    let icon_svg = manifest.plugin.icon.as_ref().and_then(|name| {
        read_icon(&dir, name)
            .inspect_err(|error| tracing::warn!(%error, "plugin icon left out"))
            .ok()
    });
    Ok(Some(PluginFolder {
        folder: folder.to_owned(),
        manifest,
        skills,
        icon_svg,
    }))
}

/// The text of the icon `name` of the plugin in `dir`: a file of that folder,
/// UTF-8, at most [`ICON_MAX_BYTES`] bytes.
fn read_icon(dir: &Path, name: &str) -> Result<String> {
    let file = inside(dir, &dir.join(name))?;
    let unusable = |reason: &'static str| {
        StorageError::io(&file, io::Error::new(io::ErrorKind::InvalidData, reason))
    };
    // A pipe would block the read.
    if !file.is_file() {
        return Err(unusable("the icon is not a file"));
    }
    // One byte past the bound, so a longer file is refused, not cut.
    let mut text = String::new();
    File::open(&file)
        .and_then(|open| open.take(ICON_MAX_BYTES + 1).read_to_string(&mut text))
        .map_err(|source| StorageError::io(&file, source))?;
    if u64::try_from(text.len()).is_ok_and(|length| length <= ICON_MAX_BYTES) {
        Ok(text)
    } else {
        Err(unusable("the icon is too large"))
    }
}

fn refuse_shared_ids(found: &mut Plugins) {
    let mut count: HashMap<PluginId, usize> = HashMap::new();
    for plugin in &found.plugins {
        // A copy: the plugins move out while the count is read.
        *count.entry(plugin.manifest.plugin.id.clone()).or_default() += 1;
    }
    let (shared, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut found.plugins)
        .into_iter()
        .partition(|plugin| count[&plugin.manifest.plugin.id] > 1);
    found.plugins = kept;
    found
        .refused
        .extend(shared.into_iter().map(|plugin| RefusedFolder {
            folder: plugin.folder,
            error: StorageError::SharedPluginId(plugin.manifest.plugin.id),
        }));
    found.refused.sort_by(|a, b| a.folder.cmp(&b.folder));
}

#[cfg(test)]
mod tests;
