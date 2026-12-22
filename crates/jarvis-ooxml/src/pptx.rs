//! Where a PowerPoint presentation keeps its slides.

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
