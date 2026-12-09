//! The popup surfaces (JAR-169): their wire shape, and what the core refuses
//! before it publishes a popup a plugin asked for.

#![cfg(feature = "mock")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use jarvis_protocol::mock::scenarios;
use jarvis_protocol::{
    AnswerPart, Command, DiffLine, Event, MailTemplatePart, PopupError, PopupId, PopupSurface,
    PopupSurfaceKind, PrivacyNote,
};
use serde_json::json;

/// The surface a scenario shows.
fn shown(events: Vec<jarvis_protocol::EventEnvelope>) -> PopupSurface {
    events
        .into_iter()
        .find_map(|e| match e.event {
            Event::PopupShown { surface, .. } => Some(surface),
            _ => None,
        })
        .expect("the stream shows a popup")
}

fn sources() -> PopupSurface {
    shown(scenarios::popup_sources())
}

fn invalid(surface: &PopupSurface) -> String {
    match surface.check() {
        Err(PopupError::Invalid(reason)) => reason,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn every_scenario_shows_a_surface_that_passes_its_checks() {
    let all = [
        scenarios::popup_sources(),
        scenarios::popup_screen_look(),
        scenarios::popup_file_change(),
        scenarios::popup_mail_template(),
        scenarios::popup_office_changes(),
    ];
    let kinds: Vec<_> = all
        .into_iter()
        .map(|events| {
            let surface = shown(events);
            surface.check().unwrap();
            surface.kind()
        })
        .collect();
    assert_eq!(
        kinds,
        [
            PopupSurfaceKind::Sources,
            PopupSurfaceKind::ScreenLook,
            PopupSurfaceKind::FileChange,
            PopupSurfaceKind::MailTemplate,
            PopupSurfaceKind::OfficeChanges,
        ]
    );
}

#[test]
fn a_popup_is_shown_and_closed_by_its_id() {
    let events = scenarios::popup_file_change();
    let value = serde_json::to_value(&events[0].event).unwrap();
    assert_eq!(value["type"], "popup.shown");
    assert_eq!(value["popupId"], "popup-file");
    assert_eq!(value["pluginId"], "jarvis.files");
    assert_eq!(value["privacy"], "kept_undoable");
    assert_eq!(value["surface"]["kind"], "file_change");
    assert_eq!(value["surface"]["changedAtMs"], 1_796_803_200_000_u64);
    assert_eq!(value["surface"]["status"], "applied");
    assert_eq!(
        serde_json::to_value(&events[1].event).unwrap(),
        json!({ "type": "popup.closed", "popupId": "popup-file" })
    );
    assert_eq!(events[0].turn_id, None);
    assert_eq!(
        serde_json::to_value(Command::PopupClose {
            popup_id: PopupId::new("popup-file")
        })
        .unwrap(),
        json!({ "type": "popup.close", "popupId": "popup-file" })
    );
}

#[test]
fn a_diff_line_carries_the_numbers_it_has() {
    let kept = json!({ "kind": "kept", "oldNumber": 13, "newNumber": 15, "text": "a" });
    let removed = json!({ "kind": "removed", "oldNumber": 14, "text": "b" });
    let added = json!({ "kind": "added", "newNumber": 14, "text": "c" });
    for line in [&kept, &removed, &added] {
        let parsed: DiffLine = serde_json::from_value(line.clone()).unwrap();
        assert_eq!(&serde_json::to_value(parsed).unwrap(), line);
    }
    // A removed line has no number after the change: it cannot be given one.
    let both = json!({ "kind": "removed", "oldNumber": 14, "newNumber": 14, "text": "b" });
    assert!(serde_json::from_value::<DiffLine>(both).is_err());
    let none = json!({ "kind": "added", "text": "c" });
    assert!(serde_json::from_value::<DiffLine>(none).is_err());
}

#[test]
fn data_the_protocol_does_not_know_is_refused() {
    let mut value = serde_json::to_value(sources()).unwrap();
    value["html"] = json!("<script>alert(1)</script>");
    assert!(serde_json::from_value::<PopupSurface>(value).is_err());
    let mut value = serde_json::to_value(sources()).unwrap();
    value["kind"] = json!("settings");
    assert!(serde_json::from_value::<PopupSurface>(value).is_err());
    assert!(serde_json::from_value::<PrivacyNote>(json!("nothing_left_the_computer")).is_err());
}

#[test]
fn a_source_address_must_be_a_web_page() {
    for bad in [
        "javascript:alert(1)",
        "file:///etc/passwd",
        "data:text/html,<b>",
        "//example.org",
        "ftp://example.org",
    ] {
        let PopupSurface::Sources(mut popup) = sources() else {
            unreachable!()
        };
        popup.sources[0].url = bad.into();
        assert!(
            invalid(&PopupSurface::Sources(popup)).contains("http"),
            "{bad}"
        );
    }
}

#[test]
fn a_citation_must_name_a_source() {
    for cite in [0, 5] {
        let PopupSurface::Sources(mut popup) = sources() else {
            unreachable!()
        };
        popup.answer[0].push(AnswerPart::Cite { cite });
        assert!(invalid(&PopupSurface::Sources(popup)).contains("citation"));
    }
}

#[test]
fn a_text_and_a_list_are_bounded() {
    let PopupSurface::Sources(mut popup) = sources() else {
        unreachable!()
    };
    popup.question = "é".repeat(4_097);
    assert!(invalid(&PopupSurface::Sources(popup)).contains("question"));
    let PopupSurface::Sources(mut popup) = sources() else {
        unreachable!()
    };
    popup.answer = vec![Vec::new(); 201];
    assert!(invalid(&PopupSurface::Sources(popup)).contains("answer"));
}

#[test]
fn a_look_has_an_area_and_a_diff_numbers_from_one() {
    let PopupSurface::ScreenLook(mut look) = shown(scenarios::popup_screen_look()) else {
        unreachable!()
    };
    look.area.width = 0;
    assert!(invalid(&PopupSurface::ScreenLook(look)).contains("area"));
    let PopupSurface::FileChange(mut change) = shown(scenarios::popup_file_change()) else {
        unreachable!()
    };
    change.lines.push(DiffLine::Added {
        new_number: 0,
        text: String::new(),
    });
    assert!(invalid(&PopupSurface::FileChange(change)).contains("numbers"));
}

#[test]
fn a_template_uses_only_its_own_fields() {
    let PopupSurface::MailTemplate(mut mail) = shown(scenarios::popup_mail_template()) else {
        unreachable!()
    };
    mail.body[0].push(MailTemplatePart::Field {
        field: "ghost".into(),
    });
    assert!(invalid(&PopupSurface::MailTemplate(mail.clone())).contains("ghost"));
    mail.body[0].pop();
    mail.fields.push(mail.fields[0].clone());
    assert!(invalid(&PopupSurface::MailTemplate(mail)).contains("twice"));
}

#[test]
fn a_slide_render_is_a_local_raster_image() {
    for bad in [
        "https://example.org/slide.png",
        "data:image/svg+xml;base64,PHN2Zy8+",
        "data:text/html;base64,PGI+",
        "",
    ] {
        let PopupSurface::OfficeChanges(mut office) = shown(scenarios::popup_office_changes())
        else {
            unreachable!()
        };
        office.slide.as_mut().unwrap().image = bad.into();
        assert!(
            invalid(&PopupSurface::OfficeChanges(office)).contains("render"),
            "{bad}"
        );
    }
    let PopupSurface::OfficeChanges(mut office) = shown(scenarios::popup_office_changes()) else {
        unreachable!()
    };
    office.slide.as_mut().unwrap().image =
        format!("data:image/png;base64,{}", "A".repeat(2 * 1024 * 1024));
    assert!(invalid(&PopupSurface::OfficeChanges(office)).contains("large"));
}

#[test]
fn an_action_names_a_tool() {
    let PopupSurface::FileChange(mut change) = shown(scenarios::popup_file_change()) else {
        unreachable!()
    };
    change.actions[0].tool = String::new();
    assert!(invalid(&PopupSurface::FileChange(change.clone())).contains("tool"));
    change.actions[0].tool = "files.undo".into();
    change.actions = vec![change.actions[0].clone(); 5];
    assert!(invalid(&PopupSurface::FileChange(change)).contains("actions"));
}
