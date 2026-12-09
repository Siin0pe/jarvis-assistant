//! The build's plugins on disk (spec §6.4): one folder per plugin, holding
//! its `jarvis-plugin.toml` and its skills. Read here once at start and given
//! to the core, which reads no file (ADR-0023).
//!
//! A manifest says what the permission gate knows about each tool, so it is
//! untrusted input: parsed with the protocol's checks, and every file read
//! must resolve inside its plugin's own folder. A plugin that fails any of
//! this is refused whole; the others are still read.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;

use jarvis_protocol::{PluginId, PluginManifest, SkillDoc};

use crate::confined::inside;
use crate::error::{Result, StorageError};
use crate::skills;

/// A plugin's manifest file, in its folder.
pub const MANIFEST_FILE: &str = "jarvis-plugin.toml";

/// A plugin as read from its folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginFolder {
    /// The folder's name.
    pub folder: String,
    /// Its manifest, parsed and valid.
    pub manifest: PluginManifest,
    /// Its skills, empty when the manifest names no `skills` folder.
    pub skills: Vec<SkillDoc>,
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
        match read_one(&root, &path) {
            Ok((manifest, skills)) => found.plugins.push(PluginFolder {
                folder,
                manifest,
                skills,
            }),
            Err(error) => found.refused.push(RefusedFolder { folder, error }),
        }
    }
    refuse_shared_ids(&mut found);
    Ok(found)
}

/// The plugin of `dir`, a folder of `root`.
fn read_one(root: &Path, dir: &Path) -> Result<(PluginManifest, Vec<SkillDoc>)> {
    // A link would let a folder of the build point anywhere.
    let dir = inside(root, dir)?;
    let file = inside(&dir, &dir.join(MANIFEST_FILE))?;
    let text = fs::read_to_string(&file).map_err(|source| StorageError::io(&file, source))?;
    let manifest = PluginManifest::from_toml(&text).map_err(|source| StorageError::Manifest {
        path: file.clone(),
        source: Box::new(source),
    })?;
    let skills = match manifest.engine.as_ref().and_then(|e| e.skills.as_ref()) {
        Some(relative) => skills::read_within(&dir, &inside(&dir, &dir.join(relative))?)?,
        None => Vec::new(),
    };
    Ok((manifest, skills))
}

fn refuse_shared_ids(found: &mut Plugins) {
    let mut count: HashMap<PluginId, usize> = HashMap::new();
    for plugin in &found.plugins {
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
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn manifest(id: &str, engine: &str) -> String {
        format!(
            "[plugin]\nid = \"{id}\"\nname = \"N\"\ndescription = \"D\"\nversion = \"0.1.0\"\n\
             api = \"1\"\n[engine]\n{engine}\n"
        )
    }

    const SERVER: &str = "mcp = [{ name = \"main\", bin = \"jarvis-x\" }]";

    /// Writes a plugin folder `name` under `root` with `text` as manifest.
    fn folder(root: &Path, name: &str, text: &str) -> PathBuf {
        let dir = root.join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(MANIFEST_FILE), text).unwrap();
        dir
    }

    fn names(found: &Plugins) -> (Vec<&str>, Vec<&str>) {
        (
            found.plugins.iter().map(|p| p.folder.as_str()).collect(),
            found.refused.iter().map(|r| r.folder.as_str()).collect(),
        )
    }

    #[test]
    fn reads_each_folder_with_its_skills() {
        let root = tempfile::tempdir().unwrap();
        folder(root.path(), "b", &manifest("jarvis.b", SERVER));
        let a = folder(
            root.path(),
            "a",
            &manifest("jarvis.a", "skills = \"skills/\""),
        );
        fs::create_dir(a.join("skills")).unwrap();
        fs::write(a.join("skills/mail.md"), "# Mail").unwrap();
        fs::write(root.path().join("README.md"), "not a plugin").unwrap();

        let found = read(root.path()).unwrap();

        assert_eq!(names(&found), (vec!["a", "b"], vec![]));
        assert_eq!(found.plugins[0].manifest.plugin.id.as_str(), "jarvis.a");
        assert_eq!(
            found.plugins[0].skills,
            [SkillDoc {
                name: "mail".to_owned(),
                text: "# Mail".to_owned()
            }]
        );
        assert_eq!(found.plugins[1].skills, Vec::<SkillDoc>::new());
    }

    /// The repository's own plugins load: the test plugin's manifest is what
    /// the application's tests and a development build read.
    #[test]
    fn the_repository_plugins_are_accepted() {
        let found = read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins")).unwrap();
        assert!(found.refused.is_empty(), "{:?}", found.refused);
        // Not the exact list: each new plugin would break it, and every folder
        // is either accepted or refused.
        assert!(names(&found).0.contains(&"echo"), "{:?}", names(&found));
    }

    #[test]
    fn a_missing_root_holds_no_plugin() {
        let root = tempfile::tempdir().unwrap();
        let found = read(&root.path().join("none")).unwrap();
        assert_eq!(names(&found), (vec![], vec![]));
    }

    #[test]
    fn a_root_that_cannot_be_listed_is_an_error() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("plugins");
        fs::write(&file, "a file").unwrap();
        assert!(matches!(read(&file), Err(StorageError::Io { .. })));
    }

    #[test]
    fn a_bad_folder_is_refused_and_the_others_read() {
        let root = tempfile::tempdir().unwrap();
        folder(root.path(), "good", &manifest("jarvis.good", SERVER));
        folder(
            root.path(),
            "typo",
            &manifest("jarvis.typo", "readonly = 1"),
        );
        fs::create_dir(root.path().join("empty")).unwrap();
        let skills = folder(
            root.path(),
            "noskills",
            &manifest("jarvis.noskills", "skills = \"gone/\""),
        );
        assert!(!skills.join("gone").exists());

        let found = read(root.path()).unwrap();

        assert_eq!(
            names(&found),
            (vec!["good"], vec!["empty", "noskills", "typo"])
        );
        assert!(matches!(
            found.refused[2].error,
            StorageError::Manifest { .. }
        ));
    }

    #[test]
    fn two_folders_of_one_id_are_both_refused() {
        let root = tempfile::tempdir().unwrap();
        folder(root.path(), "one", &manifest("jarvis.same", SERVER));
        folder(root.path(), "two", &manifest("jarvis.same", SERVER));
        folder(root.path(), "other", &manifest("jarvis.other", SERVER));

        let found = read(root.path()).unwrap();

        assert_eq!(names(&found), (vec!["other"], vec!["one", "two"]));
        assert!(matches!(
            found.refused[0].error,
            StorageError::SharedPluginId(_)
        ));
    }

    /// A link out of the plugin's folder, for the folder itself, its
    /// manifest, its skills folder or one skill.
    #[cfg(unix)]
    #[test]
    fn a_link_out_of_the_plugin_folder_is_refused() {
        use std::os::unix::fs::symlink;

        let outside = tempfile::tempdir().unwrap();
        let elsewhere = folder(outside.path(), "p", &manifest("jarvis.away", SERVER));
        fs::create_dir(outside.path().join("skills")).unwrap();
        fs::write(outside.path().join("skills/s.md"), "# S").unwrap();

        let root = tempfile::tempdir().unwrap();
        symlink(&elsewhere, root.path().join("folder")).unwrap();
        symlink(outside.path().join("gone"), root.path().join("broken")).unwrap();
        fs::create_dir(root.path().join("manifest")).unwrap();
        symlink(
            elsewhere.join(MANIFEST_FILE),
            root.path().join("manifest").join(MANIFEST_FILE),
        )
        .unwrap();
        let dir = folder(
            root.path(),
            "skills",
            &manifest("jarvis.skills", "skills = \"skills\""),
        );
        symlink(outside.path().join("skills"), dir.join("skills")).unwrap();
        let one = folder(
            root.path(),
            "skill",
            &manifest("jarvis.skill", "skills = \"skills\""),
        );
        fs::create_dir(one.join("skills")).unwrap();
        symlink(outside.path().join("skills/s.md"), one.join("skills/s.md")).unwrap();

        // A skill linked within its own plugin is read.
        let own = folder(
            root.path(),
            "own",
            &manifest("jarvis.own", "skills = \"skills\""),
        );
        fs::create_dir(own.join("skills")).unwrap();
        fs::write(own.join("shared.md"), "# Shared").unwrap();
        symlink(own.join("shared.md"), own.join("skills/s.md")).unwrap();

        let found = read(root.path()).unwrap();

        assert_eq!(
            names(&found),
            (
                vec!["own"],
                vec!["broken", "folder", "manifest", "skill", "skills"]
            )
        );
        assert!(matches!(found.refused[0].error, StorageError::Io { .. }));
        for refused in &found.refused[1..] {
            assert!(
                matches!(refused.error, StorageError::OutsidePlugin(_)),
                "{}: {}",
                refused.folder,
                refused.error
            );
        }
    }
}
