//! A plugin's skills on disk: the `.md` files of its `skills/` folder (spec
//! §6.2). They are read here, once at start, and given to
//! the engine as [`SkillDoc`]s: the core reads no file (ADR-0023).

use std::fs;
use std::io;
use std::path::Path;

use jarvis_protocol::SkillDoc;

use crate::confined::inside;
use crate::error::{Result, StorageError};

/// The skills in `dir`, sorted by name: every `.md` file, named after it
/// without the extension. Other files are left out. Blocking file I/O: an
/// async caller runs it on a blocking thread.
///
/// # Errors
///
/// [`StorageError::Io`] when the folder or one of its skills cannot be
/// read, when a skill's file name is not valid UTF-8, or
/// [`StorageError::OutsidePlugin`] when a skill is a link out of the folder:
/// the plugin is refused whole rather than run without one of its skills
/// (`AGENTS.md`).
pub fn read(dir: &Path) -> Result<Vec<SkillDoc>> {
    let root = fs::canonicalize(dir).map_err(|source| StorageError::io(dir, source))?;
    read_within(&root, dir)
}

/// [`read`], each skill resolving inside `root`, already resolved: the
/// plugin's folder, so that a skill may link elsewhere in its own plugin.
pub(crate) fn read_within(root: &Path, dir: &Path) -> Result<Vec<SkillDoc>> {
    let mut skills = Vec::new();
    for entry in fs::read_dir(dir).map_err(|source| StorageError::io(dir, source))? {
        let path = entry
            .map_err(|source| StorageError::io(dir, source))?
            .path();
        if path.extension().is_none_or(|ext| ext != "md") {
            continue;
        }
        // A name Jarvis cannot read is an error, never a skill left out: the
        // plugin would run with only part of its skills.
        let Some(name) = path.file_stem().and_then(|stem| stem.to_str()) else {
            return Err(StorageError::Io {
                path,
                source: io::Error::new(
                    io::ErrorKind::InvalidData,
                    "the name of a skill is not valid UTF-8",
                ),
            });
        };
        let name = name.to_owned();
        let file = inside(root, &path)?;
        let text = fs::read_to_string(&file).map_err(|source| StorageError::io(&path, source))?;
        skills.push(SkillDoc { name, text });
    }
    skills.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(skills)
}

#[cfg(test)]
mod tests {
    use super::{SkillDoc, StorageError, fs, read};

    #[test]
    fn reads_the_markdown_files_sorted_by_name() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("word.md"), "Modifier un document Word").unwrap();
        fs::write(dir.path().join("mails.md"), "# Écrire un mail\n\nTon poli.").unwrap();
        fs::write(dir.path().join("notes.txt"), "pas un skill").unwrap();

        let skills = read(dir.path()).unwrap();
        assert_eq!(
            skills,
            [
                SkillDoc {
                    name: "mails".to_owned(),
                    text: "# Écrire un mail\n\nTon poli.".to_owned(),
                },
                SkillDoc {
                    name: "word".to_owned(),
                    text: "Modifier un document Word".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn a_missing_folder_is_an_error() {
        let temp = tempfile::tempdir().unwrap();
        let missing = temp.path().join("no-such-folder");
        let err = read(&missing).unwrap_err();
        assert!(
            matches!(&err, StorageError::Io { path, .. } if *path == missing),
            "{err}"
        );
    }

    #[test]
    fn an_unreadable_skill_is_an_error() {
        // A folder named like a skill cannot be read as a file.
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("agenda.md"), "# Agenda").unwrap();
        fs::create_dir(dir.path().join("mails.md")).unwrap();
        let err = read(dir.path()).unwrap_err();
        assert!(
            matches!(&err, StorageError::Io { path, .. } if path.ends_with("mails.md")),
            "{err}"
        );
    }
}
