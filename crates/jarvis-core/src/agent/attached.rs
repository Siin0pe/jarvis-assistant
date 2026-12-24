//! What the name of an attached file says of it, before anything opens it,
//! and what the words beside it are about (`screen.rs`).

mod screen;

pub(super) use screen::names_the_screen;

/// The extensions of the images a tool may show. An image under another name
/// is still read, by the tool the model calls.
const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "webp", "gif", "bmp"];

/// The extensions of the other images: no tool of Jarvis's shows them, but the
/// user speaks of them as of any image.
const OTHER_IMAGE_EXTENSIONS: [&str; 7] = ["heic", "heif", "avif", "tif", "tiff", "ico", "svg"];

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

/// Whether `path` is named as an image of a kind no tool of Jarvis's shows.
pub(super) fn is_other_image(path: &str) -> bool {
    has_extension(path, &OTHER_IMAGE_EXTENSIONS)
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
    use super::*;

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
