//! What reads: list one folder, search names under one, read a file.

use std::fs;

use tokio_util::sync::CancellationToken;
use walkdir::WalkDir;

use crate::error::FilesError;
use crate::part::part;
use crate::path::{LIST_MAX, Opened, READ_MAX_BYTES, absolute, found};
use crate::picture::{Picture, picture};

/// Search results at most, proposed (ADR-0063).
pub const SEARCH_MAX_RESULTS: usize = 100;
/// Entries one search visits at most, proposed (ADR-0063).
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
/// is followed, so the search stays under the folder the gate judged.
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
    let walk = WalkDir::new(folder)
        .min_depth(1)
        .follow_links(false)
        .follow_root_links(false);
    for (visited, entry) in walk.into_iter().enumerate() {
        if cancel.is_cancelled()
            || visited >= SEARCH_MAX_VISITED
            || hits.len() >= SEARCH_MAX_RESULTS
        {
            stopped = true;
            break;
        }
        let Ok(entry) = entry else {
            unread += 1;
            continue;
        };
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.contains(&query) {
            hits.push(entry.path().to_string_lossy().into_owned());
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

/// What a call gives the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// A text: a file's or one of its parts, a list, what a change did.
    Text(String),
    /// An image the model can look at.
    Image(Picture),
}

/// Part `number`, from 1, of the UTF-8 text file at `path`
/// ([`PART_MAX_BYTES`](crate::PART_MAX_BYTES)), or the image there, which has
/// no parts. What is valid text is text, whatever its first letters: « BMW »
/// starts as a BMP image does.
///
/// # Errors
///
/// The path is refused, or the file is neither, has no such part, or is over
/// [`READ_MAX_BYTES`].
pub fn read(path: &str, number: usize) -> Result<Content, FilesError> {
    let path = absolute(path)?;
    match String::from_utf8(Opened::at(path)?.whole(READ_MAX_BYTES)?) {
        Ok(text) => part(text, number).map(Content::Text),
        Err(not_text) => picture(path, not_text.into_bytes()).map(Content::Image),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let shown = read(&image.to_string_lossy(), 1).expect("read");
        assert!(matches!(shown, Content::Image(_)), "{shown:?}");
        // A text that starts as a BMP, a GIF or a WebP image does.
        for text in ["BMW 2024", "GIF animés", "Format: WEBP"] {
            let file = dir.path().join("notes.png");
            fs::write(&file, text).expect("written");
            assert_eq!(
                read(&file.to_string_lossy(), 1).expect("read"),
                Content::Text(text.to_owned())
            );
        }
    }

    #[test]
    fn a_text_is_read_in_parts_up_to_the_limit() {
        let dir = tempfile::tempdir().expect("a folder");
        let file = dir.path().join("long.txt");
        let path = file.to_string_lossy();
        let largest = usize::try_from(READ_MAX_BYTES).expect("small");
        fs::write(&file, "a".repeat(largest)).expect("written");
        let Content::Text(second) = read(&path, 2).expect("read") else {
            panic!("a text");
        };
        assert!(second.starts_with("[Part 2 of "), "{}", &second[..40]);
        fs::write(&file, "a".repeat(largest + 1)).expect("written");
        let refused = read(&path, 1).expect_err("over the limit").to_string();
        assert!(refused.ends_with("too large: 8.0 MiB at most"), "{refused}");
    }
}
