//! A change to one slide of a presentation whose parts are written here, so no
//! binary fixture is committed.

use std::path::{Path, PathBuf};

use jarvis_ooxml::{Package, fixture};
use tokio_util::sync::CancellationToken;

use super::{edit, read};
use crate::edit::Occurrences;
use crate::error::OfficeError;
use crate::powerpoint::PresentationEdit;

const NAMES: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;

/// A title cut in three runs, a picture, a list, a table, a group and a shape
/// drawn twice; then the animations of the slide.
const SHAPES: &str = concat!(
    r#"<p:sp><p:nvSpPr/><p:txBody><a:bodyPr/><a:p><a:r><a:rPr lang="fr-FR" b="1"/><a:t>Bil</a:t></a:r><a:r><a:rPr i="1"/><a:t>an 20</a:t></a:r><a:r><a:t>26 &amp; suite</a:t></a:r><a:endParaRPr sz="4400"/></a:p></p:txBody></p:sp>"#,
    r#"<p:pic><p:nvPicPr/></p:pic>"#,
    r#"<p:sp><p:txBody><a:bodyPr/><a:p><a:pPr lvl="1"/><a:r><a:rPr sz="1800"/><a:t>Un</a:t></a:r><a:br/><a:r><a:t>Bilan, page </a:t></a:r><a:fld type="slidenum"><a:t>1</a:t></a:fld></a:p><a:p><a:endParaRPr sz="2000"/></a:p></p:txBody></p:sp>"#,
    r#"<p:graphicFrame><a:tbl><a:tc><a:txBody><a:p><a:r><a:t>Bilan</a:t></a:r></a:p></a:txBody></a:tc></a:tbl></p:graphicFrame>"#,
    r#"<p:grpSp><p:sp><p:txBody><a:p><a:r><a:t>groupe</a:t></a:r></a:p></p:txBody></p:sp></p:grpSp>"#,
    r#"<mc:AlternateContent xmlns:mc="mc"><mc:Choice><p:sp><p:txBody><a:p><a:r><a:t>double</a:t></a:r></a:p></p:txBody></p:sp></mc:Choice><mc:Fallback><p:sp><p:txBody><a:p><a:r><a:t>double</a:t></a:r></a:p></p:txBody></p:sp></mc:Fallback></mc:AlternateContent>"#,
);

fn deck(dir: &Path, verifier: &str) -> PathBuf {
    let path = dir.join("Présentation.pptx");
    let slide = |shapes: &str| {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><p:sld {NAMES}><p:cSld><p:spTree><p:nvGrpSpPr/><p:grpSpPr/>{shapes}</p:spTree></p:cSld><p:timing><p:tnLst/></p:timing></p:sld>"#
        )
    };
    let first = slide(SHAPES);
    let second =
        slide(r"<p:sp><p:txBody><a:p><a:r><a:t>Bilan de fin</a:t></a:r></a:p></p:txBody></p:sp>");
    // The order is the list's, not the parts' numbers.
    let presentation = format!(
        r#"<p:presentation {NAMES}><p:sldIdLst><p:sldId id="256" r:id="rId9"/><p:sldId id="257" r:id="rId2"/></p:sldIdLst>{verifier}</p:presentation>"#
    );
    let link = |id: &str, target: &str| {
        format!(
            r#"<Relationship Id="{id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="{target}"/>"#
        )
    };
    let links = format!(
        "<Relationships>{}{}</Relationships>",
        link("rId2", "slides/slide1.xml"),
        link("rId9", "/ppt/slides/slide2.xml")
    );
    Package::new(path.clone())
        .write(&[
            ("[Content_Types].xml", b"<Types/>"),
            ("ppt/presentation.xml", presentation.as_bytes()),
            ("ppt/_rels/presentation.xml.rels", links.as_bytes()),
            ("ppt/slides/slide1.xml", second.as_bytes()),
            ("ppt/slides/slide2.xml", first.as_bytes()),
            ("ppt/media/image1.png", b"\x89PNG"),
        ])
        .unwrap();
    path
}

fn change(path: &Path, change: &PresentationEdit) -> Result<String, OfficeError> {
    edit(path.to_str().unwrap(), change, &CancellationToken::new())
}

fn replace(slide: i32, find: &str, replace: &str) -> PresentationEdit {
    PresentationEdit::Replace {
        slide,
        find: find.to_owned(),
        replace: replace.to_owned(),
        which: Occurrences::All,
    }
}

fn insert(slide: i32, shape: i32, text: &str) -> PresentationEdit {
    PresentationEdit::Insert {
        slide,
        shape,
        text: text.to_owned(),
    }
}

fn texts(path: &Path, slide: i32) -> Vec<(i32, String)> {
    let mut slides = read(path.to_str().unwrap(), Some(slide)).unwrap();
    let slide = slides.remove(0);
    slide
        .shapes
        .into_iter()
        .map(|shape| (shape.index, shape.text))
        .collect()
}

fn xml(path: &Path) -> String {
    String::from_utf8(fixture::part(path, "ppt/slides/slide2.xml").unwrap()).unwrap()
}

#[test]
fn slides_are_read_in_the_presentations_order_with_the_shapes_own_numbers() {
    let dir = tempfile::tempdir().unwrap();
    let path = deck(dir.path(), "");
    let expected = [
        (1, "Bilan 2026 & suite"),
        // The second is a picture: it counts, and has no text.
        (3, "Un\nBilan, page 1\n"),
        (4, "Bilan"),
        (5, "groupe"),
        (6, "double"),
    ];
    assert_eq!(
        texts(&path, 1),
        expected.map(|(index, text)| (index, text.to_owned()))
    );
    let all = read(path.to_str().unwrap(), None).unwrap();
    let numbers: Vec<i32> = all.iter().map(|slide| slide.number).collect();
    assert_eq!(numbers, [1, 2]);
    assert_eq!(all[1].shapes[0].text, "Bilan de fin");
}

#[test]
fn a_text_cut_in_runs_is_replaced_in_the_look_of_its_first_letter() {
    let dir = tempfile::tempdir().unwrap();
    let path = deck(dir.path(), "");
    let before = fixture::part(&path, "ppt/slides/slide1.xml").unwrap();
    change(&path, &replace(1, "Bilan", "Résumé")).unwrap();
    assert_eq!(texts(&path, 1)[0].1, "Résumé 2026 & suite");
    assert_eq!(texts(&path, 1)[1].1, "Un\nRésumé, page 1\n");
    assert_eq!(texts(&path, 1)[2].1, "Résumé");
    let slide = xml(&path);
    for kept in [
        r#"<a:r><a:rPr lang="fr-FR" b="1"/><a:t>Résumé</a:t></a:r><a:r><a:rPr i="1"/><a:t> 20</a:t></a:r><a:r><a:t>26 &amp; suite</a:t></a:r><a:endParaRPr sz="4400"/>"#,
        r#"<a:fld type="slidenum"><a:t>1</a:t></a:fld>"#,
        "<p:timing><p:tnLst/></p:timing>",
        "<p:pic><p:nvPicPr/></p:pic>",
    ] {
        assert!(slide.contains(kept), "{slide}");
    }
    // The other slide says « Bilan » too, and is not asked for.
    assert_eq!(
        fixture::part(&path, "ppt/slides/slide1.xml").unwrap(),
        before
    );
}

#[test]
fn a_first_replacement_changes_the_first_occurrence_of_the_slide_only() {
    let dir = tempfile::tempdir().unwrap();
    let path = deck(dir.path(), "");
    let first = PresentationEdit::Replace {
        slide: 1,
        find: "Bilan".to_owned(),
        replace: "Point".to_owned(),
        which: Occurrences::First,
    };
    change(&path, &first).unwrap();
    assert_eq!(texts(&path, 1)[0].1, "Point 2026 & suite");
    assert_eq!(texts(&path, 1)[1].1, "Un\nBilan, page 1\n");
    assert_eq!(texts(&path, 1)[2].1, "Bilan");
}

#[test]
fn a_replacement_may_delete_break_a_line_or_hold_what_it_replaces() {
    let dir = tempfile::tempdir().unwrap();
    let path = deck(dir.path(), "");
    change(&path, &replace(1, "an 2026", "\nan")).unwrap();
    assert_eq!(texts(&path, 1)[0].1, "Bil\nan & suite");
    assert!(
        xml(&path).contains(r#"<a:br><a:rPr i="1"/></a:br><a:r><a:rPr i="1"/><a:t>an</a:t></a:r>"#)
    );
    change(&path, &replace(1, "groupe", "groupe groupe")).unwrap();
    assert_eq!(texts(&path, 1)[3].1, "groupe groupe");
    change(&path, &replace(1, "groupe", "")).unwrap();
    assert_eq!(texts(&path, 1)[3].1, " ");
    // Both drawings of a shape say the same, even for the first occurrence.
    let first = PresentationEdit::Replace {
        slide: 1,
        find: "double".to_owned(),
        replace: "unique".to_owned(),
        which: Occurrences::First,
    };
    change(&path, &first).unwrap();
    assert_eq!(xml(&path).matches("<a:t>unique</a:t>").count(), 2);
}

#[test]
fn an_inserted_text_ends_its_shape_and_each_line_is_a_paragraph() {
    let dir = tempfile::tempdir().unwrap();
    let path = deck(dir.path(), "");
    change(&path, &insert(1, 1, " !\r\nLigne <2>")).unwrap();
    assert_eq!(texts(&path, 1)[0].1, "Bilan 2026 & suite !\nLigne <2>");
    // An empty paragraph takes the look its end announces.
    change(&path, &insert(1, 3, "Deux")).unwrap();
    assert_eq!(texts(&path, 1)[1].1, "Un\nBilan, page 1\nDeux");
    assert!(xml(&path).contains(
        r#"<a:p><a:r><a:rPr sz="2000"/><a:t>Deux</a:t></a:r><a:endParaRPr sz="2000"/></a:p>"#
    ));
}

#[test]
fn what_cannot_be_changed_is_refused_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = deck(dir.path(), "");
    let before = std::fs::read(&path).unwrap();
    assert!(matches!(
        change(&path, &replace(1, "absent", "x")),
        Err(OfficeError::NotFound(_))
    ));
    for slide in [0, 3] {
        assert!(matches!(
            change(&path, &replace(slide, "Bilan", "x")),
            Err(OfficeError::NoSlide(_))
        ));
    }
    // A picture, a table and a shape that is not there.
    for shape in [2, 4, 9] {
        assert!(change(&path, &insert(1, shape, "x")).is_err(), "{shape}");
    }
    assert!(change(&path, &insert(1, 1, "a\u{1}")).is_err());
    let cancelled = CancellationToken::new();
    cancelled.cancel();
    assert!(matches!(
        edit(path.to_str().unwrap(), &insert(1, 1, "x"), &cancelled),
        Err(OfficeError::Cancelled)
    ));
    assert_eq!(std::fs::read(&path).unwrap(), before);
    let locked = deck(dir.path(), "<p:modifyVerifier/>");
    let error = change(&locked, &insert(1, 1, "x")).unwrap_err();
    assert!(error.to_string().contains("password"), "{error}");
}
