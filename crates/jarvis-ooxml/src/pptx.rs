//! Where a PowerPoint presentation keeps its slides, and the text they hold.

use crate::error::Error;
use crate::package::Package;
use crate::relationships::relationships;
use crate::xml::Element;

/// The part that lists the presentation's slides in order.
const PRESENTATION: &str = "ppt/presentation.xml";

/// The part of each slide, in the presentation's order, hidden ones included.
///
/// # Errors
///
/// Those of [`Package::load`], and [`Error::Document`] when the file is no
/// presentation or lists a slide it lacks.
pub fn slide_parts(package: &Package) -> Result<Vec<String>, Error> {
    let unreadable = |reason: String| Error::Document {
        path: package.path().to_string_lossy().into_owned(),
        reason,
    };
    let presentation = package.load(PRESENTATION)?;
    let root = presentation
        .root()
        .filter(|root| root.local_name() == "presentation")
        .ok_or_else(|| unreadable(format!("{PRESENTATION} is not a presentation")))?;
    let links = relationships(package, PRESENTATION)?;
    root.elements()
        .filter(|element| element.local_name() == "sldIdLst")
        .flat_map(Element::elements)
        .filter(|slide| slide.local_name() == "sldId")
        .map(|slide| {
            // `id` alone is the slide's own number: the link's has a prefix.
            let id = slide
                .attrs
                .iter()
                .find(|(name, _)| name.ends_with(":id"))
                .map(|(_, id)| id.as_str());
            links
                .iter()
                .find(|link| Some(link.id.as_str()) == id)
                .map(|link| link.target.clone())
                .ok_or_else(|| unreadable("a slide has no part".to_owned()))
        })
        .collect()
}

/// The text of every `a:p` paragraph under `element`, in reading order.
///
/// A run split into pieces reads whole, a field keeps its text, `a:br` is a
/// line break, `a:tab` a tab, and equations contribute their `m:t` text.
/// Properties such as `a:pPr` and `a:rPr` and `mc:Fallback` are left out.
#[must_use]
pub fn paragraphs(element: &Element) -> Vec<String> {
    let mut paragraphs = Vec::new();
    collect_paragraphs(element, &mut paragraphs);
    paragraphs
}

fn collect_paragraphs(element: &Element, paragraphs: &mut Vec<String>) {
    match element.local_name() {
        "p" => paragraphs.push(paragraph_text(element)),
        // Properties hold no visible text, and the fallback is the same shape
        // again, for a program that cannot draw the first.
        name if name == "Fallback" || name.ends_with("Pr") => {}
        _ => {
            for child in element.elements() {
                collect_paragraphs(child, paragraphs);
            }
        }
    }
}

fn paragraph_text(paragraph: &Element) -> String {
    let mut text = String::new();
    walk_text(paragraph, &mut text);
    text
}

fn walk_text(element: &Element, text: &mut String) {
    for child in element.elements() {
        let name = child.local_name();
        if name == "Fallback" || name.ends_with("Pr") {
            continue;
        }
        match name {
            "t" => text.push_str(&child.text()),
            "br" => text.push('\n'),
            "tab" => text.push('\t'),
            _ => walk_text(child, text),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::xml::parse;

    use super::paragraphs;

    #[test]
    fn paragraphs_read_equations_and_leave_out_properties_and_fallback() {
        let source = r#"<p:sld xmlns:p="p" xmlns:a="a" xmlns:a14="a14" xmlns:m="m" xmlns:mc="mc">
            <p:spTree>
                <p:sp>
                    <p:txBody>
                        <a:p>
                            <a:pPr><a:tabLst><a:tab pos="1" algn="l"/></a:tabLst></a:pPr>
                            <a:r><a:rPr sz="1800"/><a:t>Avant </a:t></a:r>
                            <a14:m><m:oMath><m:r><m:t>x+1</m:t></m:r></m:oMath></a14:m>
                            <a:br/>
                            <a:tab/>
                            <a:r><a:t>après</a:t></a:r>
                        </a:p>
                        <a:p><a:endParaRPr sz="2000"/></a:p>
                    </p:txBody>
                </p:sp>
                <mc:AlternateContent>
                    <mc:Choice><p:sp><p:txBody><a:p><a:r><a:t>double</a:t></a:r></a:p></p:txBody></p:sp></mc:Choice>
                    <mc:Fallback><p:sp><p:txBody><a:p><a:r><a:t>double</a:t></a:r></a:p></p:txBody></p:sp></mc:Fallback>
                </mc:AlternateContent>
            </p:spTree>
        </p:sld>"#;
        let document = parse(source.as_bytes()).expect("the slide parses");
        let root = document.root().expect("a root");
        assert_eq!(paragraphs(root), ["Avant x+1\n\taprès", "", "double"]);
    }
}
