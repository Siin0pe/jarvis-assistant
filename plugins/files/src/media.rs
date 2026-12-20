//! Bounded local images for a model with vision, via the guarded files.read path.
use crate::error::FilesError;
use crate::path::{absolute, read_bytes};
use base64::Engine as _;
use rmcp::model::ContentBlock;

/// Bound the encoded tool response separately from the picker threshold.
const IMAGE_BYTES: u64 = 8 * 1024 * 1024;

pub(crate) fn is_image(path: &str) -> bool {
    std::path::Path::new(path)
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| {
            ["png", "jpg", "jpeg"]
                .iter()
                .any(|kind| ext.eq_ignore_ascii_case(kind))
        })
}

pub(crate) fn image(path: &str) -> Result<ContentBlock, FilesError> {
    let path = absolute(path)?;
    let bytes = read_bytes(path, IMAGE_BYTES)?;
    let mime = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        "image/jpeg"
    } else {
        return Err(FilesError::NotImage(path.to_owned()));
    };
    Ok(ContentBlock::image(
        base64::engine::general_purpose::STANDARD.encode(bytes),
        mime,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_disguised_text_and_handles_case() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("photo.JPG");
        std::fs::write(&file, "not an image").unwrap();
        assert!(is_image(&file.to_string_lossy()));
        assert!(image(&file.to_string_lossy()).is_err());
    }
}
