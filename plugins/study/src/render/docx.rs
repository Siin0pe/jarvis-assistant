//! A document as the blocks of a Word file: titles, headings, bullets and
//! paragraphs, the styles `jarvis-ooxml` writes.

use jarvis_ooxml::docx::Block;

use crate::document::{Document, Part, plain};

/// The Word blocks of `document`.
pub(crate) fn blocks(document: &Document) -> Vec<Block> {
    // Copies: every format's writer borrows the document, as the sheet's caller
    // reads its title after the write.
    let mut blocks = vec![
        Block::Paragraph(document.kind.clone()),
        Block::Title(document.title.clone()),
    ];
    if let Some(course) = &document.course {
        blocks.push(Block::Paragraph(course.clone()));
    }
    for part in &document.parts {
        match part {
            Part::Heading(text) => blocks.push(Block::Heading(text.clone())),
            Part::Subheading(text) => blocks.push(Block::Subheading(text.clone())),
            Part::Text(text) | Part::Source(text) => blocks.push(Block::Paragraph(plain(text))),
            Part::Bullets(items) => {
                blocks.extend(items.iter().map(|item| Block::Bullet(plain(item))));
            }
            Part::Definitions(definitions) => {
                blocks.extend(definitions.iter().map(|definition| {
                    Block::Bullet(format!(
                        "{} : {}",
                        definition.term,
                        plain(&definition.meaning)
                    ))
                }));
            }
            Part::Code(example) => {
                blocks.extend(
                    example
                        .code
                        .lines()
                        .filter(|line| !line.trim().is_empty())
                        .map(|line| Block::Paragraph(line.trim_end().to_owned())),
                );
                if let Some(caption) = &example.caption {
                    blocks.push(Block::Paragraph(plain(caption)));
                }
            }
            Part::Callout(callout) => {
                blocks.push(Block::Subheading(callout.title.clone()));
                blocks.extend(callout.items.iter().map(|item| Block::Bullet(plain(item))));
            }
        }
    }
    blocks
}

#[cfg(test)]
mod tests {
    use super::{Block, Document, Part, blocks};
    use jarvis_protocol::Lang;

    use crate::document::{Callout, CodeExample, Tone};

    #[test]
    fn each_part_takes_a_word_block() {
        let document = Document {
            kind: "Fiche de révision".to_owned(),
            title: "Pointeurs".to_owned(),
            course: Some("TP 2".to_owned()),
            language: Lang::Fr,
            parts: vec![
                Part::Callout(Callout {
                    tone: Tone::Key,
                    title: "À retenir".to_owned(),
                    items: vec!["`*p` lit la valeur.".to_owned()],
                }),
                Part::Heading("Déclarer".to_owned()),
                Part::Code(CodeExample {
                    language: Some("c".to_owned()),
                    code: "int x = 1;\n\nint *p = &x;".to_owned(),
                    caption: None,
                }),
            ],
        };
        assert_eq!(
            blocks(&document),
            [
                Block::Paragraph("Fiche de révision".to_owned()),
                Block::Title("Pointeurs".to_owned()),
                Block::Paragraph("TP 2".to_owned()),
                Block::Subheading("À retenir".to_owned()),
                Block::Bullet("*p lit la valeur.".to_owned()),
                Block::Heading("Déclarer".to_owned()),
                Block::Paragraph("int x = 1;".to_owned()),
                Block::Paragraph("int *p = &x;".to_owned()),
            ]
        );
    }
}
