//! The plugin's HTML template: one page in Jarvis's light colours, with
//! framed boxes, coloured code and a print style for A4 paper.

use std::fmt::Write as _;

use crate::document::{Callout, CodeExample, Document, Part, Tone, inline};
use crate::render::code::{Token, highlight};

/// The page's style: the light theme of the HUD (`tokens.css`), Saira when
/// installed, and a print style that keeps a box or a code example on one
/// page.
const STYLE: &str = r#"
:root { --text: #0b1f29; --soft: #2c4855; --muted: #3f5d6b; --accent: #075e7a;
  --raised: #e4eef2; --key: #dcf0f7; --warn: #8a4a00; --warn-bg: #fbe3df; --ok: #0d6648; }
* { box-sizing: border-box; }
body { margin: 0; background: #f4f8fa; color: var(--text);
  font: 15px/1.55 "Saira", system-ui, "Segoe UI", sans-serif; }
main { max-width: 820px; margin: 32px auto; background: #fff; padding: 48px 56px;
  border-radius: 12px; box-shadow: 0 1px 3px rgba(11, 31, 41, .08); }
header { border-bottom: 2px solid var(--accent); padding-bottom: 16px; margin-bottom: 24px; }
.kind { margin: 0; color: var(--accent); font-weight: 600; font-size: 14px; }
h1 { margin: 4px 0 0; font-size: 30px; line-height: 1.2; }
.course { margin: 6px 0 0; color: var(--muted); }
h2 { color: var(--accent); font-size: 20px; margin: 32px 0 8px; }
h3 { color: var(--soft); font-size: 16px; margin: 24px 0 6px; }
p { margin: 8px 0; }
ul { padding-left: 22px; margin: 8px 0; }
li { margin: 4px 0; }
dl { display: grid; grid-template-columns: max-content 1fr; gap: 6px 16px; margin: 12px 0; }
dt { font-weight: 600; }
dd { margin: 0; }
code { font-family: ui-monospace, "Cascadia Code", Consolas, monospace; font-size: .92em;
  background: var(--raised); padding: 1px 5px; border-radius: 4px; }
figure { margin: 16px 0; }
pre { margin: 0; background: var(--raised); padding: 14px 16px; border-radius: 8px;
  overflow-x: auto; font-size: 13.5px; line-height: 1.5; }
pre code { background: none; padding: 0; font-size: 1em; }
figcaption { color: var(--muted); font-size: 13px; margin-top: 6px; }
.kw { color: var(--accent); font-weight: 600; }
.str { color: var(--ok); }
.com { color: var(--muted); font-style: italic; }
.num { color: var(--warn); }
aside { border-left: 4px solid var(--accent); background: var(--key);
  border-radius: 0 8px 8px 0; padding: 12px 18px; margin: 20px 0; }
aside.warning { border-color: var(--warn); background: var(--warn-bg); }
aside.summary { border-color: var(--ok); background: var(--raised); }
.box-title { margin: 0 0 4px; font-weight: 700; }
aside ul, aside p { margin: 4px 0 0; }
.source { color: var(--muted); font-size: 13px; margin-top: 4px; }
@page { size: A4; margin: 18mm; }
@media print {
  body { background: #fff; }
  main { margin: 0; padding: 0; max-width: none; box-shadow: none; }
  pre, aside, figure, dl { break-inside: avoid; }
  h2, h3 { break-after: avoid; }
}
"#;

/// The whole HTML page of `document`.
pub(crate) fn render(document: &Document) -> String {
    let mut html = String::with_capacity(8 * 1024);
    // Writing to a `String` cannot fail.
    write!(
        html,
        "<!DOCTYPE html>\n<html lang=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{}</title>\n<style>{STYLE}</style>\n</head>\n<body>\n<main>\n<header>\n\
         <p class=\"kind\">{}</p>\n<h1>{}</h1>\n",
        document.language.code(),
        escape(&document.title),
        escape(&document.kind),
        escape(&document.title),
    )
    .ok();
    if let Some(course) = &document.course {
        writeln!(html, "<p class=\"course\">{}</p>", escape(course)).ok();
    }
    html.push_str("</header>\n");
    for part in &document.parts {
        part_html(&mut html, part);
    }
    html.push_str("</main>\n</body>\n</html>\n");
    html
}

/// Appends one part.
fn part_html(html: &mut String, part: &Part) {
    match part {
        Part::Heading(text) => {
            writeln!(html, "<h2>{}</h2>", escape(text)).ok();
        }
        Part::Subheading(text) => {
            writeln!(html, "<h3>{}</h3>", escape(text)).ok();
        }
        Part::Text(text) => {
            writeln!(html, "<p>{}</p>", rich(text)).ok();
        }
        Part::Source(text) => {
            writeln!(html, "<p class=\"source\">{}</p>", escape(text)).ok();
        }
        Part::Bullets(items) => list(html, items),
        Part::Definitions(definitions) => {
            html.push_str("<dl>\n");
            for definition in definitions {
                writeln!(
                    html,
                    "<dt>{}</dt><dd>{}</dd>",
                    escape(&definition.term),
                    rich(&definition.meaning)
                )
                .ok();
            }
            html.push_str("</dl>\n");
        }
        Part::Code(example) => code_html(html, example),
        Part::Callout(callout) => callout_html(html, callout),
    }
}

/// Appends a list of points.
fn list(html: &mut String, items: &[String]) {
    html.push_str("<ul>\n");
    for item in items {
        writeln!(html, "<li>{}</li>", rich(item)).ok();
    }
    html.push_str("</ul>\n");
}

/// Appends a code example, its tokens in their colours.
fn code_html(html: &mut String, example: &CodeExample) {
    html.push_str("<figure>\n<pre><code>");
    for (index, line) in highlight(example.language.as_deref(), &example.code)
        .iter()
        .enumerate()
    {
        if index > 0 {
            html.push('\n');
        }
        for (token, text) in line {
            let class = match token {
                Token::Plain => None,
                Token::Keyword => Some("kw"),
                Token::Literal => Some("str"),
                Token::Comment => Some("com"),
                Token::Number => Some("num"),
            };
            match class {
                Some(class) => {
                    write!(html, "<span class=\"{class}\">{}</span>", escape(text)).ok();
                }
                None => html.push_str(&escape(text)),
            }
        }
    }
    html.push_str("</code></pre>\n");
    if let Some(caption) = &example.caption {
        writeln!(html, "<figcaption>{}</figcaption>", rich(caption)).ok();
    }
    html.push_str("</figure>\n");
}

/// Appends a framed box.
fn callout_html(html: &mut String, callout: &Callout) {
    let class = match callout.tone {
        Tone::Key => "key",
        Tone::Warning => "warning",
        Tone::Summary => "summary",
    };
    writeln!(
        html,
        "<aside class=\"{class}\">\n<p class=\"box-title\">{}</p>",
        escape(&callout.title)
    )
    .ok();
    match callout.items.as_slice() {
        [only] => {
            writeln!(html, "<p>{}</p>", rich(only)).ok();
        }
        items => list(html, items),
    }
    html.push_str("</aside>\n");
}

/// `text` escaped, its parts between backticks as `<code>`.
fn rich(text: &str) -> String {
    let mut html = String::with_capacity(text.len());
    for (code, piece) in inline(text) {
        if code {
            write!(html, "<code>{}</code>", escape(piece)).ok();
        } else {
            html.push_str(&escape(piece));
        }
    }
    html
}

/// `text` with the characters HTML reads as markup escaped.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(c),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::{Callout, CodeExample, Document, Part, Tone, render};
    use crate::document::{Definition, Language};

    fn document(parts: Vec<Part>) -> Document {
        Document {
            kind: "Fiche de révision".to_owned(),
            title: "Les <pointeurs>".to_owned(),
            course: Some("TP 2".to_owned()),
            language: Language::Fr,
            parts,
        }
    }

    #[test]
    fn the_page_escapes_the_model_s_text() {
        let html = render(&document(vec![Part::Text(
            "<script>alert(1)</script> & `a < b`".to_owned(),
        )]));
        assert!(
            html.contains("<title>Les &lt;pointeurs&gt;</title>"),
            "{html}"
        );
        assert!(
            html.contains(
                "<p>&lt;script&gt;alert(1)&lt;/script&gt; &amp; <code>a &lt; b</code></p>"
            ),
            "{html}"
        );
        assert!(!html.contains("<script>"), "{html}");
        assert!(
            html.starts_with("<!DOCTYPE html>\n<html lang=\"fr\">"),
            "{html}"
        );
    }

    #[test]
    fn each_part_takes_its_element() {
        let html = render(&document(vec![
            Part::Callout(Callout {
                tone: Tone::Warning,
                title: "Pièges à éviter".to_owned(),
                items: vec!["Un pointeur non initialisé.".to_owned()],
            }),
            Part::Definitions(vec![Definition {
                term: "Pointeur".to_owned(),
                meaning: "Une adresse.".to_owned(),
            }]),
            Part::Code(CodeExample {
                language: Some("c".to_owned()),
                code: "int *p;".to_owned(),
                caption: Some("Déclaration".to_owned()),
            }),
        ]));
        assert!(
            html.contains(
                "<aside class=\"warning\">\n<p class=\"box-title\">Pièges à éviter</p>\n\
                 <p>Un pointeur non initialisé.</p>"
            ),
            "{html}"
        );
        assert!(
            html.contains("<dt>Pointeur</dt><dd>Une adresse.</dd>"),
            "{html}"
        );
        assert!(
            html.contains("<pre><code><span class=\"kw\">int</span> *p;</code></pre>"),
            "{html}"
        );
        assert!(
            html.contains("<figcaption>Déclaration</figcaption>"),
            "{html}"
        );
    }
}
