//! What reads: list one folder, search names under one, read a file.

use std::fs;

use tokio_util::sync::CancellationToken;
use walkdir::WalkDir;

use crate::error::FilesError;
use crate::path::{LIST_MAX, Opened, READ_MAX_BYTES, absolute, as_text, found};

/// Search results at most, proposed (ADR-0063).
pub const SEARCH_MAX_RESULTS: usize = 100;
/// Entries one search visits at most, proposed (ADR-0063).
pub const SEARCH_MAX_VISITED: usize = 100_000;
/// The largest image read: 8 MiB, proposed (ADR-0126).
pub const IMAGE_MAX_BYTES: u64 = 8 * 1024 * 1024;
/// Bytes read to tell an image: a PNG's signature is 8 bytes long, a JPEG's
/// is 3.
const SIGNATURE_BYTES: u64 = 8;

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

/// A file's content, as [`read`] gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// A UTF-8 text file, whole.
    Text(String),
    /// An image the model can look at.
    Image {
        /// Its kind, `image/png` or `image/jpeg`.
        mime_type: &'static str,
        /// The file, whole.
        bytes: Vec<u8>,
    },
}

/// The content of a UTF-8 text file of at most
/// [`READ_MAX_BYTES`](crate::READ_MAX_BYTES), or of a PNG or JPEG image of at
/// most [`IMAGE_MAX_BYTES`]. The bytes say which it is, never the name.
///
/// # Errors
///
/// The path is refused, or the file is neither, or too large.
pub fn read(path: &str) -> Result<Content, FilesError> {
    let path = absolute(path)?;
    let mut file = Opened::at(path)?;
    if let Some(mime_type) = image_type(file.first(SIGNATURE_BYTES)?) {
        let bytes = file.whole(IMAGE_MAX_BYTES)?;
        return Ok(Content::Image { mime_type, bytes });
    }
    as_text(path, file.whole(READ_MAX_BYTES)?).map(Content::Text)
}

/// The type of the image that starts with `head`, when it is one of the two
/// kinds given to the model: a capture's and a photo's.
fn image_type(head: &[u8]) -> Option<&'static str> {
    infer::get(head)
        .map(|kind| kind.mime_type())
        .filter(|mime| matches!(*mime, "image/png" | "image/jpeg"))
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

    /// A PNG's signature, then `len` bytes more.
    fn png(len: usize) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        bytes.resize(bytes.len() + len, 0);
        bytes
    }

    #[test]
    fn an_image_is_told_by_its_bytes_whatever_its_name() {
        let dir = tempfile::tempdir().expect("a folder");
        let jpeg = vec![0xff, 0xd8, 0xff, 0xe0, 0, 16];
        for (name, bytes, mime_type) in [
            ("capture.txt", png(20), "image/png"),
            ("photo", jpeg, "image/jpeg"),
        ] {
            let file = dir.path().join(name);
            fs::write(&file, &bytes).expect("written");
            assert_eq!(
                read(&file.to_string_lossy()).expect("read"),
                Content::Image { mime_type, bytes }
            );
        }
        let text = dir.path().join("notes.png");
        fs::write(&text, "bonjour").expect("written");
        assert_eq!(
            read(&text.to_string_lossy()).expect("read"),
            Content::Text("bonjour".to_owned())
        );
    }

    #[test]
    fn an_image_has_a_limit_of_its_own_and_another_binary_is_refused() {
        let dir = tempfile::tempdir().expect("a folder");
        let file = dir.path().join("photo.png");
        let path = file.to_string_lossy();
        let largest = usize::try_from(IMAGE_MAX_BYTES).expect("small") - png(0).len();
        fs::write(&file, png(largest)).expect("written");
        assert!(matches!(read(&path), Ok(Content::Image { .. })));
        fs::write(&file, png(largest + 1)).expect("written");
        assert!(matches!(read(&path), Err(FilesError::TooLarge(_))));
        // A GIF, which `infer` knows and Jarvis does not show.
        fs::write(&file, b"GIF89a\xff\xff").expect("written");
        assert!(matches!(read(&path), Err(FilesError::NotText(_))));
    }
}
