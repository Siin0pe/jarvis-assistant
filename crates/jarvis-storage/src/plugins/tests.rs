use std::path::PathBuf;

use super::{MANIFEST_FILE, Path, Plugins, SkillDoc, StorageError, fs, read};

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
    let skills = folder(
        root.path(),
        "noskills",
        &manifest("jarvis.noskills", "skills = \"gone/\""),
    );
    assert!(!skills.join("gone").exists());

    let found = read(root.path()).unwrap();

    assert_eq!(names(&found), (vec!["good"], vec!["noskills", "typo"]));
    assert!(matches!(
        found.refused[1].error,
        StorageError::Manifest { .. }
    ));
}

/// A folder with no manifest, such as a plugin's data folder when the data
/// folder and the installation are one, is set aside: no plugin, no refusal.
#[test]
fn a_folder_without_a_manifest_is_set_aside_not_refused() {
    let root = tempfile::tempdir().unwrap();
    folder(
        root.path(),
        "reminders",
        &manifest("jarvis.reminders", SERVER),
    );
    let data = root.path().join("jarvis.reminders");
    fs::create_dir(&data).unwrap();
    fs::write(data.join("reminders.json"), "{}").unwrap();
    fs::create_dir(root.path().join("empty")).unwrap();

    let found = read(root.path()).unwrap();

    assert_eq!(names(&found), (vec!["reminders"], vec![]));
    assert_eq!(found.without_manifest, ["empty", "jarvis.reminders"]);
}

/// A manifest that is a link leading nowhere is a manifest Jarvis cannot
/// read: the folder is refused, never set aside as holding none.
#[cfg(unix)]
#[test]
fn a_manifest_link_leading_nowhere_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("broken");
    fs::create_dir(&dir).unwrap();
    std::os::unix::fs::symlink(root.path().join("gone"), dir.join(MANIFEST_FILE)).unwrap();

    let found = read(root.path()).unwrap();

    assert_eq!(names(&found), (vec![], vec!["broken"]));
    assert_eq!(found.without_manifest, Vec::<String>::new());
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

/// A plugin with a window and `icon.svg` as its icon, under `root`.
fn iconed(root: &Path) -> PathBuf {
    let text = "[plugin]\nid = \"jarvis.a\"\nname = \"N\"\ndescription = \"D\"\n\
                version = \"0.1.0\"\napi = \"1\"\nicon = \"icon.svg\"\n\
                [front.window]\npage = \"window/index.html\"\n";
    folder(root, "a", text)
}

/// The icon read for the plugin of `root`, which is accepted either way.
fn icon_of(root: &Path) -> Option<String> {
    let found = read(root).unwrap();
    assert_eq!(names(&found), (vec!["a"], vec![]));
    found.plugins[0].icon_svg.clone()
}

#[test]
fn reads_the_icon_of_a_plugin() {
    let root = tempfile::tempdir().unwrap();
    let dir = iconed(root.path());
    fs::write(dir.join("icon.svg"), "<svg/>").unwrap();

    assert_eq!(icon_of(root.path()).as_deref(), Some("<svg/>"));
}

#[test]
fn an_icon_that_cannot_be_used_is_left_out_and_the_plugin_kept() {
    let root = tempfile::tempdir().unwrap();
    let dir = iconed(root.path());
    let icon = dir.join("icon.svg");
    assert_eq!(icon_of(root.path()), None, "missing");

    let bound = usize::try_from(super::ICON_MAX_BYTES).unwrap();
    fs::write(&icon, "a".repeat(bound)).unwrap();
    assert!(icon_of(root.path()).is_some(), "at the bound");
    fs::write(&icon, "a".repeat(bound + 1)).unwrap();
    assert_eq!(icon_of(root.path()), None, "too large");

    fs::write(&icon, [0xff, 0xfe]).unwrap();
    assert_eq!(icon_of(root.path()), None, "not text");

    fs::remove_file(&icon).unwrap();
    fs::create_dir(&icon).unwrap();
    assert_eq!(icon_of(root.path()), None, "a folder");
}

#[cfg(unix)]
#[test]
fn an_icon_that_leads_out_of_its_plugin_is_left_out() {
    let root = tempfile::tempdir().unwrap();
    let dir = iconed(root.path());
    fs::write(root.path().join("elsewhere.svg"), "<svg/>").unwrap();
    std::os::unix::fs::symlink(root.path().join("elsewhere.svg"), dir.join("icon.svg")).unwrap();

    assert_eq!(icon_of(root.path()), None);
}
