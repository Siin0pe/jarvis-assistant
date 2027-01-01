//! What reads: list one folder, search names under one, read a file.

use std::collections::VecDeque;
use std::fs;
use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::document::{self, DOCUMENT_MAX_BYTES, Document};
use crate::error::FilesError;
use crate::path::{LIST_MAX, Opened, READ_MAX_BYTES, absolute, found};
use crate::picture::{Picture, picture};
use crate::save::Edited;

/// Search results at most, proposed.
pub const SEARCH_MAX_RESULTS: usize = 100;
/// Entries one search visits at most, proposed.
pub const SEARCH_MAX_VISITED: usize = 100_000;

/// The entries of one folder, never deeper: a folder ends with `/`.
///
/// # Errors
///
/// The path is refused, or the folder cannot be read.
pub fn list(path: &str) -> Result<String, FilesError> {
    let folder = absolute(path)?;
    found(folder)?;
    let mut entries = fs::read_dir(folder).map_err(FilesError::io(folder))?;
    let mut names = Vec::new();
    for entry in entries.by_ref().take(LIST_MAX) {
        let entry = entry.map_err(FilesError::io(folder))?;
        let kind = entry.file_type().map_err(FilesError::io(entry.path()))?;
        let mark = if kind.is_dir() { "/" } else { "" };
        names.push(format!("{}{mark}", entry.file_name().to_string_lossy()));
    }
    names.sort();
    if entries.next().is_some() {
        names.push(format!("[only {LIST_MAX} entries are listed]"));
    }
    if names.is_empty() {
        return Ok("The folder is empty.".to_owned());
    }
    Ok(names.join("\n"))
}

/// The paths under a folder whose name holds `query`, case ignored. No link
/// is followed, so the search stays under the folder the gate judged. It goes
/// level by level: a large folder visited first cannot use up the bounds
/// before what sits near the top is seen.
///
/// # Errors
///
/// The path is refused, the query is empty, or the folder cannot be read.
pub fn search(path: &str, query: &str, cancel: &CancellationToken) -> Result<String, FilesError> {
    let folder = absolute(path)?;
    if query.is_empty() {
        return Err(FilesError::Empty("the query"));
    }
    found(folder)?;
    // The folder itself unreadable is an error, not an empty result.
    fs::read_dir(folder).map_err(FilesError::io(folder))?;
    let query = query.to_lowercase();
    let mut hits = Vec::new();
    let mut unread = 0_usize;
    let mut stopped = false;
    let mut folders = VecDeque::from([folder.to_path_buf()]);
    let mut visited = 0_usize;
    'walk: while let Some(current) = folders.pop_front() {
        let entries = match entries_of(&current) {
            Ok(Some(entries)) => entries,
            Ok(None) => continue,
            Err(_) => {
                unread += 1;
                continue;
            }
        };
        for entry in entries {
            if cancel.is_cancelled()
                || visited >= SEARCH_MAX_VISITED
                || hits.len() >= SEARCH_MAX_RESULTS
            {
                stopped = true;
                break 'walk;
            }
            visited += 1;
            let Ok(entry) = entry else {
                unread += 1;
                continue;
            };
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if name.contains(&query) {
                hits.push(entry.path().to_string_lossy().into_owned());
            }
            // The type of the entry itself: a link or a junction is no folder.
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => folders.push_back(entry.path()),
                Ok(_) => {}
                Err(_) => unread += 1,
            }
        }
    }
    if hits.is_empty() {
        hits.push("Nothing found.".to_owned());
    }
    if stopped {
        hits.push("[the search stopped before the end]".to_owned());
    }
    if unread > 0 {
        hits.push(format!("[{unread} entries could not be read]"));
    }
    Ok(hits.join("\n"))
}

/// The entries of `folder`, `None` when it is a link: what was a folder when
/// it was listed may be one by now, and `read_dir` would follow it. Only the
/// folder itself is read again, not those above it.
fn entries_of(folder: &Path) -> std::io::Result<Option<fs::ReadDir>> {
    if fs::symlink_metadata(folder)?.is_symlink() {
        return Ok(None);
    }
    fs::read_dir(folder).map(Some)
}

/// What a call gives the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// A text: a file's, a list, what a change did.
    Text(String),
    /// What a write or an edit changed.
    Edited(Edited),
    /// An image the model can look at.
    Image(Picture),
}

/// The text of the file at `path`, or the image there: the core knows what the
/// model can take, and reads a long text in parts (ADR-0236). A document is
/// told by its extension and gives its text. Anything else is told by its
/// bytes: what is valid UTF-8 is text, whatever its first letters (« BMW »
/// starts as a BMP image does), and a CSV may be in another encoding.
///
/// # Errors
///
/// The path is refused, the file is none of these, is over its limit
/// ([`READ_MAX_BYTES`], or what one part of an Office file may hold for a
/// document), or the call is cancelled while a document is read.
pub fn read(path: &str, cancel: &CancellationToken) -> Result<Content, FilesError> {
    let path = absolute(path)?;
    let opened = Opened::at(path)?;
    if let Some(kind) = Document::of(path) {
        let bytes = opened.whole(DOCUMENT_MAX_BYTES)?;
        let max = usize::try_from(READ_MAX_BYTES).unwrap_or(usize::MAX);
        return document::text(kind, path, &bytes, max, cancel).map(Content::Text);
    }
    match String::from_utf8(opened.whole(READ_MAX_BYTES)?) {
        Ok(text) => Ok(Content::Text(text)),
        Err(not_text) if document::is_delimited(path) => {
            document::decoded(path, not_text.as_bytes()).map(Content::Text)
        }
        Err(not_text) => picture(path, not_text.into_bytes()).map(Content::Image),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CancellationToken, Content, LIST_MAX, READ_MAX_BYTES, SEARCH_MAX_RESULTS, fs, list, read,
        search,
    };

    #[test]
    fn a_list_does_not_go_down() {
        let dir = tempfile::tempdir().expect("a folder");
        fs::create_dir(dir.path().join("sub")).expect("created");
        fs::write(dir.path().join("sub").join("inner"), "").expect("written");
        let listed = list(&dir.path().to_string_lossy()).expect("listed");
        assert_eq!(listed, "sub/");
    }

    #[test]
    fn a_search_finds_a_name_deeper_whatever_its_case() {
        let dir = tempfile::tempdir().expect("a folder");
        fs::create_dir(dir.path().join("sub")).expect("created");
        fs::write(dir.path().join("sub").join("Report.txt"), "").expect("written");
        let root = dir.path().to_string_lossy();
        let found = search(&root, "report", &CancellationToken::new()).expect("searched");
        assert!(found.ends_with("Report.txt"), "{found}");
        let cancelled = CancellationToken::new();
        cancelled.cancel();
        let stopped = search(&root, "report", &cancelled).expect("searched");
        assert!(!stopped.contains("Report.txt"), "{stopped}");
    }

    #[test]
    fn a_list_past_the_limit_is_cut_and_says_so() {
        let dir = tempfile::tempdir().expect("a folder");
        for index in 0..=LIST_MAX {
            fs::write(dir.path().join(format!("f{index:04}")), "").expect("written");
        }
        let listed = list(&dir.path().to_string_lossy()).expect("listed");
        let lines: Vec<&str> = listed.lines().collect();
        assert_eq!(lines.len(), LIST_MAX + 1, "the cut entries and the notice");
        assert_eq!(
            lines.last().copied(),
            Some("[only 1000 entries are listed]")
        );
    }

    #[test]
    fn a_list_at_the_limit_is_whole() {
        let dir = tempfile::tempdir().expect("a folder");
        for index in 0..LIST_MAX {
            fs::write(dir.path().join(format!("f{index:04}")), "").expect("written");
        }
        let listed = list(&dir.path().to_string_lossy()).expect("listed");
        assert_eq!(listed.lines().count(), LIST_MAX);
        assert!(!listed.contains("[only"), "no notice at the limit");
    }

    #[test]
    fn a_search_gives_names_never_what_a_file_holds() {
        let dir = tempfile::tempdir().expect("a folder");
        fs::create_dir(dir.path().join(".ssh")).expect("created");
        let key = dir.path().join(".ssh").join("id_key");
        fs::write(&key, "hunter2").expect("written");
        let root = dir.path().to_string_lossy();
        let by_name = search(&root, "id_key", &CancellationToken::new()).expect("searched");
        assert_eq!(by_name, key.to_string_lossy());
        let by_content = search(&root, "hunter2", &CancellationToken::new()).expect("searched");
        assert_eq!(by_content, "Nothing found.");
    }

    #[test]
    fn a_search_gives_what_is_near_before_what_is_deep() {
        let dir = tempfile::tempdir().expect("a folder");
        for branch in ["a", "b"] {
            let deep = dir.path().join(branch).join("deep");
            fs::create_dir_all(&deep).expect("created");
            fs::write(deep.join("report_deep"), "").expect("written");
            fs::write(dir.path().join(branch).join("report_near"), "").expect("written");
        }
        let root = dir.path().to_string_lossy();
        let found = search(&root, "report", &CancellationToken::new()).expect("searched");
        let order: Vec<bool> = found.lines().map(|line| line.ends_with("near")).collect();
        assert_eq!(order, [true, true, false, false], "{found}");
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_became_a_link_is_not_read() {
        let dir = tempfile::tempdir().expect("a folder");
        let outside = tempfile::tempdir().expect("another folder");
        let link = dir.path().join("away");
        std::os::unix::fs::symlink(outside.path(), &link).expect("linked");
        assert!(super::entries_of(&link).expect("looked at").is_none());
        assert!(super::entries_of(dir.path()).expect("read").is_some());
    }

    #[test]
    fn a_search_past_the_result_limit_stops_and_says_so() {
        let dir = tempfile::tempdir().expect("a folder");
        for index in 0..=SEARCH_MAX_RESULTS {
            fs::write(dir.path().join(format!("note{index:03}")), "").expect("written");
        }
        let found = search(
            &dir.path().to_string_lossy(),
            "note",
            &CancellationToken::new(),
        )
        .expect("searched");
        let lines: Vec<&str> = found.lines().collect();
        assert_eq!(
            lines.len(),
            SEARCH_MAX_RESULTS + 1,
            "the results and the notice"
        );
        assert_eq!(
            lines.last().copied(),
            Some("[the search stopped before the end]")
        );
    }

    #[test]
    fn a_search_that_fills_the_limit_exactly_is_whole() {
        let dir = tempfile::tempdir().expect("a folder");
        for index in 0..SEARCH_MAX_RESULTS {
            fs::write(dir.path().join(format!("note{index:03}")), "").expect("written");
        }
        let found = search(
            &dir.path().to_string_lossy(),
            "note",
            &CancellationToken::new(),
        )
        .expect("searched");
        assert_eq!(found.lines().count(), SEARCH_MAX_RESULTS);
        assert!(!found.contains("stopped"), "no notice at the limit");
    }

    #[cfg(unix)]
    #[test]
    fn a_search_follows_no_link_out_of_its_folder() {
        let outside = tempfile::tempdir().expect("a folder");
        fs::write(outside.path().join("secret-key"), "").expect("written");
        let dir = tempfile::tempdir().expect("a folder");
        std::os::unix::fs::symlink(outside.path(), dir.path().join("door")).expect("linked");
        let root = dir.path().to_string_lossy();
        let found = search(&root, "secret", &CancellationToken::new()).expect("searched");
        assert_eq!(found, "Nothing found.");
    }

    /// A white pixel, as a BMP.
    const PIXEL: &[u8] = b"BM\x3a\0\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0\x01\0\0\0\x01\0\0\0\
        \x01\0\x18\0\0\0\0\0\x04\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\xff\xff\xff\0";

    #[test]
    fn a_file_is_told_by_its_bytes_whatever_its_name() {
        let dir = tempfile::tempdir().expect("a folder");
        let image = dir.path().join("photo.txt");
        fs::write(&image, PIXEL).expect("written");
        let shown = read(&image.to_string_lossy(), &CancellationToken::new()).expect("read");
        assert!(matches!(shown, Content::Image(_)), "{shown:?}");
        // A text that starts as a BMP, a GIF or a WebP image does.
        for text in ["BMW 2024", "GIF animés", "Format: WEBP"] {
            let file = dir.path().join("notes.png");
            fs::write(&file, text).expect("written");
            assert_eq!(
                read(&file.to_string_lossy(), &CancellationToken::new()).expect("read"),
                Content::Text(text.to_owned())
            );
        }
    }

    #[test]
    fn a_text_is_read_whole_up_to_the_limit() {
        let dir = tempfile::tempdir().expect("a folder");
        let file = dir.path().join("long.txt");
        let path = file.to_string_lossy();
        let largest = usize::try_from(READ_MAX_BYTES).expect("small");
        fs::write(&file, "a".repeat(largest)).expect("written");
        let Content::Text(text) = read(&path, &CancellationToken::new()).expect("read") else {
            panic!("a text");
        };
        assert_eq!(text.len(), largest);
        fs::write(&file, "a".repeat(largest + 1)).expect("written");
        let refused = read(&path, &CancellationToken::new())
            .expect_err("over the limit")
            .to_string();
        assert!(refused.ends_with("too large: 8.0 MiB at most"), "{refused}");
    }
}
