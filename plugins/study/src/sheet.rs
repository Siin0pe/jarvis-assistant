//! The revision sheet the model composed, written as a Word document.

use jarvis_ooxml::docx::{self, Block};
use tokio_util::sync::CancellationToken;

use crate::error::StudyError;

/// The most a sheet's content may hold: 32 KiB, proposed (JAR-33). A one-page
/// sheet is far below, and the core bounds the model's whole answer by the
/// profile's context.
pub const MAX_SHEET_BYTES: usize = 32 * 1024;

/// The longest title a sheet or an exercises document takes: 200 characters,
/// proposed (JAR-33), the call rule's longest request when « Jarvis » does not
/// open the sentence (JAR-95).
pub const MAX_TITLE_CHARS: usize = 200;

/// Writes the sheet at `path`: `title` and the blocks of `content`, one per
/// line — `# Heading`, `## Subheading`, `- Bullet` or a paragraph.
///
/// # Errors
///
/// [`StudyError::Invalid`] when the title or the content is empty or past its
/// limit, [`StudyError::Cancelled`] when the call is cancelled before the
/// file is written, and the errors of [`jarvis_ooxml::docx::write`] when the
/// path or the document cannot be written.
pub(crate) fn write(
    path: &str,
    title: &str,
    content: &str,
    cancel: &CancellationToken,
) -> Result<(), StudyError> {
    let title = title.trim();
    check_title(title, "sheet")?;
    check_content(content, "sheet", MAX_SHEET_BYTES)?;
    if cancel.is_cancelled() {
        return Err(StudyError::Cancelled);
    }
    docx::write(path, &blocks(title, content))?;
    Ok(())
}

/// Checks a title the model composed for `what`.
///
/// # Errors
///
/// [`StudyError::Invalid`] when the title is empty or longer than
/// [`MAX_TITLE_CHARS`] characters.
pub(crate) fn check_title(title: &str, what: &str) -> Result<(), StudyError> {
    if title.trim().is_empty() {
        return Err(StudyError::Invalid(format!("the {what}'s title is empty")));
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(StudyError::Invalid(format!(
            "the {what}'s title is longer than {MAX_TITLE_CHARS} characters"
        )));
    }
    Ok(())
}

/// Checks a content the model composed for `what`, up to `max_bytes` of UTF-8.
///
/// # Errors
///
/// [`StudyError::Invalid`] when the content is empty or longer than
/// `max_bytes`.
pub(crate) fn check_content(content: &str, what: &str, max_bytes: usize) -> Result<(), StudyError> {
    if content.trim().is_empty() {
        return Err(StudyError::Invalid(format!("the {what} is empty")));
    }
    if content.len() > max_bytes {
        return Err(StudyError::Invalid(format!(
            "the {what} is longer than {} KiB",
            max_bytes >> 10
        )));
    }
    Ok(())
}

/// The document's blocks: the title first, then one per line of `content`.
pub(crate) fn blocks(title: &str, content: &str) -> Vec<Block> {
    let mut blocks = vec![Block::Title(title.to_owned())];
    for line in content.lines() {
        let line = line.trim_end_matches('\r');
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed
            .strip_prefix("### ")
            .or_else(|| trimmed.strip_prefix("## "))
        {
            blocks.push(Block::Subheading(rest.trim().to_owned()));
        } else if let Some(rest) = trimmed.strip_prefix("# ") {
            blocks.push(Block::Heading(rest.trim().to_owned()));
        } else if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .or_else(|| trimmed.strip_prefix("• "))
        {
            blocks.push(Block::Bullet(rest.trim().to_owned()));
        } else {
            blocks.push(Block::Paragraph(trimmed.trim_end().to_owned()));
        }
    }
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blocks_follow_the_lines_of_the_sheet() {
        let blocks = blocks(
            "Fiche",
            "# Notions\n## Définitions\n### Formules\n- Une notion\n* Une autre\n• Une troisième\n\nSources : page 1.",
        );
        assert_eq!(
            blocks,
            [
                Block::Title("Fiche".to_owned()),
                Block::Heading("Notions".to_owned()),
                Block::Subheading("Définitions".to_owned()),
                Block::Subheading("Formules".to_owned()),
                Block::Bullet("Une notion".to_owned()),
                Block::Bullet("Une autre".to_owned()),
                Block::Bullet("Une troisième".to_owned()),
                Block::Paragraph("Sources : page 1.".to_owned()),
            ]
        );
    }

    #[test]
    fn a_sheet_is_written_and_read_back() {
        let dir = tempfile::tempdir().expect("a folder");
        let path = dir.path().join("sheet.docx");
        let path = path.to_str().expect("the path is UTF-8");
        write(
            path,
            "Fiche",
            "# Notion\n- Définition\n\nSources : page 1.",
            &CancellationToken::new(),
        )
        .expect("the sheet is written");
        assert_eq!(
            jarvis_ooxml::docx::read(path).expect("the sheet reads"),
            "Fiche\nNotion\n• Définition\nSources : page 1."
        );
    }

    #[test]
    fn an_empty_sheet_is_refused() {
        let dir = tempfile::tempdir().expect("a folder");
        let path = dir.path().join("sheet.docx");
        let path = path.to_str().expect("the path is UTF-8");
        let error = write(path, "Fiche", "  \n", &CancellationToken::new())
            .expect_err("an empty sheet is refused");
        assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
        assert!(!std::path::Path::new(path).exists());
    }

    #[test]
    fn a_sheet_past_its_limit_is_refused() {
        let dir = tempfile::tempdir().expect("a folder");
        let path = dir.path().join("sheet.docx");
        let path = path.to_str().expect("the path is UTF-8");
        let content = "x".repeat(MAX_SHEET_BYTES + 1);
        let error = write(path, "Fiche", &content, &CancellationToken::new())
            .expect_err("a sheet past the limit is refused");
        assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
    }

    #[test]
    fn a_cancelled_sheet_writes_nothing() {
        let dir = tempfile::tempdir().expect("a folder");
        let path = dir.path().join("sheet.docx");
        let path = path.to_str().expect("the path is UTF-8");
        let cancel = CancellationToken::new();
        cancel.cancel();
        let error = write(path, "Fiche", "Notion", &cancel).expect_err("the write is cancelled");
        assert!(matches!(error, StudyError::Cancelled), "{error:?}");
        assert!(!std::path::Path::new(path).exists());
    }
}
