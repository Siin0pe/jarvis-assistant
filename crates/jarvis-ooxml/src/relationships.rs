//! The links from a part of a package to the others.

use quick_xml::escape::unescape;

use crate::error::Error;
use crate::package::Package;
use crate::xml::Element;

/// One link from a part to another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relationship {
    /// Its id, which the part names the link by.
    pub id: String,
    /// Its type, an address whose last word says what the link leads to.
    pub kind: String,
    /// The part it leads to, from the package's root.
    pub target: String,
}

/// The links of `part`, those that leave the package left out; none when it
/// has no links.
///
/// # Errors
///
/// Those of [`Package::load`].
pub fn relationships(package: &Package, part: &str) -> Result<Vec<Relationship>, Error> {
    let links = relationships_part(part);
    if !package.has_part(&links)? {
        return Ok(Vec::new());
    }
    let document = package.load(&links)?;
    let folder = part.rsplit_once('/').map_or("", |(folder, _)| folder);
    Ok(document
        .root()
        .into_iter()
        .flat_map(Element::elements)
        .filter(|link| link.attr("TargetMode") != Some("External"))
        .filter_map(|link| {
            Some(Relationship {
                id: link.attr("Id")?.to_owned(),
                kind: link.attr("Type")?.to_owned(),
                target: resolve(folder, &unescape(link.attr("Target")?).ok()?),
            })
        })
        .collect())
}

/// The part that holds the links of `part`.
#[must_use]
pub fn relationships_part(part: &str) -> String {
    let (folder, name) = part.rsplit_once('/').unwrap_or(("", part));
    format!("{folder}/_rels/{name}.rels")
}

/// A link's target, from the package's root: absolute, or relative to the
/// folder of the part that holds the link.
fn resolve(folder: &str, target: &str) -> String {
    let mut path: Vec<&str> = if target.starts_with('/') {
        Vec::new()
    } else {
        folder.split('/').collect()
    };
    for step in target.split('/') {
        match step {
            "" | "." => {}
            ".." => {
                path.pop();
            }
            step => path.push(step),
        }
    }
    path.join("/")
}

#[cfg(test)]
mod tests {
    use super::{relationships_part, resolve};

    #[test]
    fn a_target_is_read_from_the_folder_of_its_part_or_from_the_root() {
        for (target, expected) in [
            ("slides/slide1.xml", "ppt/slides/slide1.xml"),
            ("./slides/slide1.xml", "ppt/slides/slide1.xml"),
            ("/ppt/slides/slide1.xml", "ppt/slides/slide1.xml"),
            ("../docProps/app.xml", "docProps/app.xml"),
        ] {
            assert_eq!(resolve("ppt", target), expected, "{target}");
        }
        assert_eq!(
            relationships_part("ppt/presentation.xml"),
            "ppt/_rels/presentation.xml.rels"
        );
    }
}
