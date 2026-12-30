//! What the name of an attached file says of it, before anything opens it.

/// The extensions of the images a tool may show. An image under another name
/// is still read, by the tool the model calls.
const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "webp", "gif", "bmp"];

/// The name of the file at `path`, on either system's paths.
pub(super) fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The extension of the file `path` names, on either system's paths; `None`
/// for a name with no dot, or whose only dot comes first (`.gitignore`).
pub(super) fn extension(path: &str) -> Option<&str> {
    let (stem, extension) = file_name(path).rsplit_once('.')?;
    (!stem.is_empty() && !extension.is_empty()).then_some(extension)
}

/// Whether `path` is named as an image.
pub(crate) fn is_image(path: &str) -> bool {
    has_extension(path, &IMAGE_EXTENSIONS)
}

/// The extensions of the files whose text comes a cell or a shape a line, with
/// its name: its lines are not those the user sees.
const PIECES_EXTENSIONS: [&str; 5] = ["xlsx", "xlsm", "pptx", "pptm", "ppsx"];

/// Whether the lines of the text read at `path` are lines for the user too.
pub(super) fn has_lines(path: &str) -> bool {
    !has_extension(path, &PIECES_EXTENSIONS)
}

/// Whether the tool that reads `path` may leave out the end of a long text: a
/// PDF is read as a course, whose text has a limit of its own.
pub(super) fn may_lack_its_end(path: &str) -> bool {
    has_extension(path, &["pdf"])
}

/// Whether `path` ends with one of `extensions`.
fn has_extension(path: &str, extensions: &[&str]) -> bool {
    extension(path).is_some_and(|extension| {
        extensions
            .iter()
            .any(|known| known.eq_ignore_ascii_case(extension))
    })
}

#[cfg(test)]
mod tests {
    use super::{extension, is_image};

    #[test]
    fn an_extension_is_what_follows_the_names_last_dot() {
        for (path, expected) in [
            (r"C:\Users\me.doe\Photo 1.PNG", Some("PNG")),
            ("/home/me/archive.tar.gz", Some("gz")),
            ("/home/me.doe/notes", None),
            ("/home/me/.gitignore", None),
            ("/home/me/draft.", None),
        ] {
            assert_eq!(extension(path), expected, "{path}");
        }
        assert!(is_image("/home/me/a.JPeG"));
        assert!(!is_image("/home/me/png"));
    }
}
