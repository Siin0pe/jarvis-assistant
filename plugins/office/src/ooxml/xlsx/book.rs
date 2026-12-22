//! A workbook's package: where its sheets and tables are, and the parts a
//! change touches beside the sheet.

use quick_xml::escape::unescape;

use super::cell::forget_results;
use jarvis_ooxml::package::Package;
use jarvis_ooxml::xml::{self, Document, Element, Node};

use crate::error::OfficeError;
use crate::excel::{Area, Position};

const WORKBOOK: &str = "xl/workbook.xml";
const CONTENT_TYPES: &str = "[Content_Types].xml";

/// The children of `workbook` that the schema puts before `calcPr`
/// (`CT_Workbook`, ECMA-376 part 1, §18.2.27).
const BEFORE_CALC_PR: [&str; 9] = [
    "fileVersion",
    "fileSharing",
    "workbookPr",
    "workbookProtection",
    "bookViews",
    "sheets",
    "functionGroups",
    "externalReferences",
    "definedNames",
];

/// One link from a part to another.
struct Relationship {
    id: String,
    kind: String,
    /// The part it leads to, from the package's root.
    target: String,
}

/// An open package and its `workbook.xml`.
pub(super) struct Book {
    package: Package,
    workbook: Document,
}

impl Book {
    pub(super) fn open(package: Package) -> Result<Self, OfficeError> {
        let workbook = load(&package, WORKBOOK)?;
        let book = Self { package, workbook };
        if book.root().is_none() {
            return Err(book.unreadable(format!("{WORKBOOK} is not a workbook")));
        }
        Ok(book)
    }

    fn root(&self) -> Option<&Element> {
        self.workbook.root().filter(|root| root.name == "workbook")
    }

    pub(super) fn load(&self, part: &str) -> Result<Document, OfficeError> {
        load(&self.package, part)
    }

    /// A refusal that names the file.
    pub(super) fn unreadable(&self, reason: String) -> OfficeError {
        unreadable(&self.package, reason)
    }

    /// Whether the file asks a spreadsheet to compute its formulas when it
    /// opens it: the results it holds may then be old.
    pub(super) fn awaits_calculation(&self) -> bool {
        self.root()
            .and_then(|root| root.child("calcPr"))
            .and_then(|calculation| calculation.attr("fullCalcOnLoad"))
            .is_some_and(is_true)
    }

    /// The part that holds the sheet `name`, compared as Excel does, without
    /// case.
    pub(super) fn sheet_part(&self, name: &str) -> Result<String, OfficeError> {
        let wanted = name.to_lowercase();
        let id = self
            .root()
            .and_then(|root| root.child("sheets"))
            .into_iter()
            .flat_map(elements)
            .find(|sheet| {
                sheet
                    .attr("name")
                    .and_then(|raw| unescape(raw).ok())
                    .is_some_and(|name| name.to_lowercase() == wanted)
            })
            .and_then(|sheet| {
                // Its prefix is the writer's choice, `r` as a rule.
                sheet
                    .attrs
                    .iter()
                    .find(|(key, _)| key.ends_with(":id"))
                    .map(|(_, id)| id.clone())
            })
            .ok_or_else(|| OfficeError::NoSheet(name.to_owned()))?;
        self.relationships(WORKBOOK)?
            .into_iter()
            .find(|link| link.id == id && link.kind.ends_with("/worksheet"))
            .map(|link| link.target)
            .ok_or_else(|| {
                OfficeError::Invalid(format!("{name:?} is a chart sheet: it has no cell"))
            })
    }

    /// Refuses the header of a table: Excel repairs, and so changes, a
    /// workbook whose header differs from the table's own column name.
    pub(super) fn check_tables(&self, sheet: &str, at: Position) -> Result<(), OfficeError> {
        for link in self.relationships(sheet)? {
            if !link.kind.ends_with("/table") {
                continue;
            }
            let table = self.load(&link.target)?;
            let Some(table) = table.root() else { continue };
            let has_header = table.attr("headerRowCount") != Some("0");
            if let Some(area) = table.attr("ref").and_then(Area::parse)
                && has_header
                && area.contains(at)
                && at.row == area.first.row
            {
                return Err(OfficeError::Invalid(format!(
                    "{at} is the header of a table: rename the column in a spreadsheet"
                )));
            }
        }
        Ok(())
    }

    /// Asks the next spreadsheet that opens the file to compute every formula.
    pub(super) fn recalculate_when_opened(&mut self) -> Result<(), OfficeError> {
        let package = &self.package;
        let root = self
            .workbook
            .root_mut()
            .ok_or_else(|| unreadable(package, format!("{WORKBOOK} is empty")))?;
        if root.child("calcPr").is_none() {
            let place = root
                .children
                .iter()
                .rposition(|child| {
                    matches!(child, Node::Element(element)
                        if BEFORE_CALC_PR.contains(&element.name.as_str()))
                })
                .map_or(0, |last| last + 1);
            root.children
                .insert(place, Node::Element(Element::new("calcPr")));
        }
        if let Some(calculation) = root.child_mut("calcPr") {
            calculation.set_attr("fullCalcOnLoad", "1");
        }
        Ok(())
    }

    /// The sheets but `changed` that held results, now without them: a formula
    /// of any sheet may depend on the changed cell.
    fn sheets_without_results(&self, changed: &str) -> Result<Vec<(String, Vec<u8>)>, OfficeError> {
        let mut others = Vec::new();
        for link in self.relationships(WORKBOOK)? {
            if !link.kind.ends_with("/worksheet") || link.target == changed {
                continue;
            }
            let mut sheet = self.load(&link.target)?;
            if sheet.root_mut().is_some_and(forget_results) {
                others.push((link.target, self.bytes(&sheet)?));
            }
        }
        Ok(others)
    }

    /// Writes the sheet, whose results are already forgotten, the workbook's
    /// part and the other sheets without theirs, and drops the calculation
    /// chain: it lists the cells with a formula, a spreadsheet writes it again,
    /// and Excel calls a workbook damaged when it lists a cell with none.
    pub(super) fn save(&self, part: &str, sheet: &Document) -> Result<(), OfficeError> {
        let sheet = self.bytes(sheet)?;
        let workbook = self.bytes(&self.workbook)?;
        let others = self.sheets_without_results(part)?;
        let mut changed: Vec<(&str, &[u8])> = vec![(part, &sheet), (WORKBOOK, &workbook)];
        changed.extend(
            others
                .iter()
                .map(|(name, bytes)| (name.as_str(), bytes.as_slice())),
        );
        let chain = self
            .relationships(WORKBOOK)?
            .into_iter()
            .find(|link| link.kind.ends_with("/calcChain"));
        let Some(chain) = chain else {
            self.package.change_parts(&changed, &[])?;
            return Ok(());
        };
        let links_part = relationships_part(WORKBOOK);
        let mut links = self.load(&links_part)?;
        drop_children(&mut links, |link| link.attr("Id") == Some(&chain.id));
        let name = format!("/{}", chain.target);
        let mut types = self.load(CONTENT_TYPES)?;
        drop_children(&mut types, |entry| {
            entry
                .attr("PartName")
                .is_some_and(|part| part.eq_ignore_ascii_case(&name))
        });
        let (links, types) = (self.bytes(&links)?, self.bytes(&types)?);
        changed.extend([
            (links_part.as_str(), links.as_slice()),
            (CONTENT_TYPES, types.as_slice()),
        ]);
        self.package.change_parts(&changed, &[&chain.target])?;
        Ok(())
    }

    fn bytes(&self, document: &Document) -> Result<Vec<u8>, OfficeError> {
        document
            .to_bytes()
            .map_err(|error| self.unreadable(error.to_string()))
    }

    /// The links of `part`, those that leave the package left out; none when
    /// it has no links.
    fn relationships(&self, part: &str) -> Result<Vec<Relationship>, OfficeError> {
        let links = relationships_part(part);
        if !self.package.has_part(&links)? {
            return Ok(Vec::new());
        }
        let document = self.load(&links)?;
        let folder = part.rsplit_once('/').map_or("", |(folder, _)| folder);
        Ok(document
            .root()
            .into_iter()
            .flat_map(elements)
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
}

/// The part that holds the links of `part`.
fn relationships_part(part: &str) -> String {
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

fn load(package: &Package, part: &str) -> Result<Document, OfficeError> {
    xml::parse(&package.read_part(part)?)
        .map_err(|error| unreadable(package, format!("{part}: {error}")))
}

fn unreadable(package: &Package, reason: String) -> OfficeError {
    OfficeError::Document {
        path: package.path().to_string_lossy().into_owned(),
        reason,
    }
}

/// An element's element children.
pub(super) fn elements(parent: &Element) -> impl Iterator<Item = &Element> {
    parent.children.iter().filter_map(|child| match child {
        Node::Element(element) => Some(element),
        _ => None,
    })
}

/// An element's element children, to change them.
pub(super) fn elements_mut(parent: &mut Element) -> impl Iterator<Item = &mut Element> {
    parent.children.iter_mut().filter_map(|child| match child {
        Node::Element(element) => Some(element),
        _ => None,
    })
}

fn drop_children(document: &mut Document, dropped: impl Fn(&Element) -> bool) {
    if let Some(root) = document.root_mut() {
        root.children
            .retain(|child| !matches!(child, Node::Element(element) if dropped(element)));
    }
}

/// An `xsd:boolean`.
pub(super) fn is_true(value: &str) -> bool {
    matches!(value, "1" | "true")
}
