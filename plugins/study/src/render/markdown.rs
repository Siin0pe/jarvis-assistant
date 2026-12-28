//! A document as a Markdown file: headings, lists, fenced code and quoted
//! boxes, readable as plain text too.

use std::fmt::Write as _;

use crate::document::{Document, Part};

/// The Markdown text of `document`.
pub(crate) fn render(document: &Document) -> String {
    let mut text = String::with_capacity(4 * 1024);
    // Writing to a `String` cannot fail.
    writeln!(text, "# {}\n", one_line(&document.title)).ok();
    match &document.course {
        Some(course) => writeln!(text, "*{} · {}*\n", document.kind, one_line(course)).ok(),
        None => writeln!(text, "*{}*\n", document.kind).ok(),
    };
    for part in &document.parts {
        match part {
            Part::Heading(heading) => {
                writeln!(text, "## {}\n", one_line(heading)).ok();
            }
            Part::Subheading(heading) => {
                writeln!(text, "### {}\n", one_line(heading)).ok();
            }
            Part::Text(paragraph) => {
                writeln!(text, "{paragraph}\n").ok();
            }
            Part::Source(source) => {
                writeln!(text, "*{}*\n", one_line(source)).ok();
            }
            Part::Bullets(items) => {
                for item in items {
                    writeln!(text, "- {}", one_line(item)).ok();
                }
                text.push('\n');
            }
            Part::Definitions(definitions) => {
                for definition in definitions {
                    writeln!(
                        text,
                        "- **{}** : {}",
                        one_line(&definition.term),
                        one_line(&definition.meaning)
                    )
                    .ok();
                }
                text.push('\n');
            }
            Part::Code(example) => {
                let fence = fence(&example.code);
                let language = example.language.as_deref().unwrap_or("").trim();
                writeln!(
                    text,
                    "{fence}{language}\n{}\n{fence}",
                    example.code.trim_end()
                )
                .ok();
                if let Some(caption) = &example.caption {
                    writeln!(text, "*{}*", one_line(caption)).ok();
                }
                text.push('\n');
            }
            Part::Callout(callout) => {
                writeln!(text, "> **{}**\n>", one_line(&callout.title)).ok();
                match callout.items.as_slice() {
                    [only] => {
                        writeln!(text, "> {}", one_line(only)).ok();
                    }
                    items => {
                        for item in items {
                            writeln!(text, "> - {}", one_line(item)).ok();
                        }
                    }
                }
                text.push('\n');
            }
        }
    }
    let length = text.trim_end().len();
    text.truncate(length);
    text.push('\n');
    text
}

/// `text` on one line, so a list item or a heading stays one.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A code fence longer than any run of backticks in `code`.
fn fence(code: &str) -> String {
    let mut longest = 0;
    let mut run = 0;
    for c in code.chars() {
        if c == '`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    "`".repeat((longest + 1).max(3))
}

#[cfg(test)]
mod tests {
    use super::{Document, Part, fence, render};
    use jarvis_protocol::Lang;

    use crate::document::{Callout, CodeExample, Tone};

    #[test]
    fn each_part_takes_its_markdown() {
        let document = Document {
            kind: "Fiche de révision".to_owned(),
            title: "Pointeurs".to_owned(),
            course: Some("TP 2".to_owned()),
            language: Lang::Fr,
            parts: vec![
                Part::Callout(Callout {
                    tone: Tone::Key,
                    title: "À retenir".to_owned(),
                    items: vec!["Une adresse.".to_owned(), "`*p` lit.".to_owned()],
                }),
                Part::Heading("Déclarer".to_owned()),
                Part::Code(CodeExample {
                    language: Some("c".to_owned()),
                    code: "int *p;\n".to_owned(),
                    caption: None,
                }),
                Part::Source("Source : page 2".to_owned()),
            ],
        };
        assert_eq!(
            render(&document),
            "# Pointeurs\n\n*Fiche de révision · TP 2*\n\n> **À retenir**\n>\n> - Une adresse.\n\
             > - `*p` lit.\n\n## Déclarer\n\n```c\nint *p;\n```\n\n*Source : page 2*\n"
        );
    }

    #[test]
    fn a_fence_is_longer_than_the_backticks_of_the_code() {
        assert_eq!(fence("let s = \"```\";"), "````");
        assert_eq!(fence("x"), "```");
    }
}
