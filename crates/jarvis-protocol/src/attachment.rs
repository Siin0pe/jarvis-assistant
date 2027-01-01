//! The files a typed request points to (`turn.submit`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The paths of the files the user attached to a request: at least one, none
/// empty, each once, in the order they were chosen.
///
/// Paths alone, never a content or the tool that reads them: attaching a file
/// gives no right on it, and the gate judges each read as any other
/// (ADR-0240). A request with no file holds no such list, so « no file » is
/// written one way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(try_from = "Vec<String>")]
#[ts(export, type = "Array<string>")]
pub struct AttachedFiles(Vec<String>);

impl AttachedFiles {
    /// The paths, in the order they were chosen.
    #[must_use]
    pub fn paths(&self) -> &[String] {
        &self.0
    }

    /// The files' names without their folders, on either system's paths.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|path| {
            path.rsplit(['/', '\\'])
                .find(|name| !name.is_empty())
                .unwrap_or(path)
        })
    }
}

/// Why a list of paths is not [`AttachedFiles`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AttachedFilesError {
    /// The list holds no path.
    #[error("no file is attached")]
    NoFile,
    /// One of the paths is empty.
    #[error("an attached file has no path")]
    EmptyPath,
    /// The same path is there twice.
    #[error("a file is attached twice")]
    Twice,
}

impl TryFrom<Vec<String>> for AttachedFiles {
    type Error = AttachedFilesError;

    fn try_from(paths: Vec<String>) -> Result<Self, Self::Error> {
        if paths.is_empty() {
            return Err(AttachedFilesError::NoFile);
        }
        if paths.iter().any(String::is_empty) {
            return Err(AttachedFilesError::EmptyPath);
        }
        let mut seen = std::collections::HashSet::with_capacity(paths.len());
        if !paths.iter().all(|path| seen.insert(path.as_str())) {
            return Err(AttachedFilesError::Twice);
        }
        Ok(Self(paths))
    }
}

#[cfg(test)]
mod tests {
    use super::AttachedFiles;

    #[test]
    fn a_list_holds_at_least_one_path_none_empty_each_once() {
        let read = |json: &str| serde_json::from_str::<AttachedFiles>(json);
        let two = read(r#"["C:\\a.pdf","/tmp/b.png"]"#).unwrap();
        assert_eq!(two.paths(), ["C:\\a.pdf", "/tmp/b.png"]);
        assert_eq!(two.names().collect::<Vec<_>>(), ["a.pdf", "b.png"]);
        assert_eq!(
            serde_json::to_string(&two).unwrap(),
            r#"["C:\\a.pdf","/tmp/b.png"]"#
        );
        for refused in ["[]", r#"[""]"#, r#"["/a","/a"]"#, r#"[{"path":"/a"}]"#] {
            assert!(read(refused).is_err(), "{refused}");
        }
    }
}
