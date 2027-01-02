use jarvis_protocol::{ChatMessage, MemoryItem, TurnContext};

use super::super::tests::{PARIS, context};
use super::{ORIGIN, PROCEDURES, RECALLED, local_datetime, message};

/// What the model is told beside the request.
fn told(context: &TurnContext, memories: &[MemoryItem]) -> String {
    match message(context, memories).unwrap() {
        ChatMessage::Context(text) => text,
        other => panic!("not a context: {other:?}"),
    }
}

#[test]
fn the_block_says_where_it_comes_from() {
    let prompt = told(&context(), &[]);
    assert!(prompt.starts_with(&format!("[{ORIGIN}\n")), "{prompt}");
}

#[test]
fn the_applications_context_is_told() {
    let mut context = context();
    context.extra_context = vec![
        "Le presse-papiers contient une adresse.".to_owned(),
        "L'agenda est vide.".to_owned(),
    ];
    let prompt = told(&context, &[]);
    assert!(
        prompt.contains(".\nLe presse-papiers contient une adresse.\nL'agenda est vide.]"),
        "{prompt}"
    );
}

#[test]
fn lists_the_recalled_preferences_as_context_only() {
    let item = |content: &str| MemoryItem {
        id: jarvis_protocol::MemoryId::new(content),
        kind: jarvis_protocol::MemoryKind::Preference,
        content: content.to_owned(),
        task: None,
        source_session: None,
        created_at_ms: jarvis_protocol::Timestamp::new(0),
    };
    let context = context();
    let none = told(&context, &[]);
    assert!(!none.contains(RECALLED), "{none}");
    assert!(!none.contains(PROCEDURES), "{none}");
    let some = told(&context, &[item("mets du jazz"), item("météo à Lyon")]);
    assert!(
        some.contains(&format!("{RECALLED}\n- mets du jazz\n- météo à Lyon]")),
        "{some}"
    );
}

#[test]
fn lists_recalled_procedures_under_their_own_heading_before_other_memories() {
    let procedure = MemoryItem {
        id: jarvis_protocol::MemoryId::new("p1"),
        kind: jarvis_protocol::MemoryKind::Procedure,
        content: "un plan puis des exemples".to_owned(),
        task: Some("fiche de révision".to_owned()),
        source_session: None,
        created_at_ms: jarvis_protocol::Timestamp::new(0),
    };
    let preference = MemoryItem {
        id: jarvis_protocol::MemoryId::new("m1"),
        kind: jarvis_protocol::MemoryKind::Preference,
        content: "sois bref".to_owned(),
        task: None,
        source_session: None,
        created_at_ms: jarvis_protocol::Timestamp::new(0),
    };
    let context = context();
    let both = told(&context, &[procedure.clone(), preference]);
    let expected = format!(
        "{PROCEDURES}\n- fiche de révision: un plan puis des exemples\n{RECALLED}\n- sois bref]"
    );
    assert!(both.contains(&expected), "{both}");
    assert!(PROCEDURES.contains("when the task matches"), "{PROCEDURES}");

    let only_procedure = told(&context, &[procedure]);
    assert!(only_procedure.contains(PROCEDURES), "{only_procedure}");
    assert!(!only_procedure.contains(RECALLED), "{only_procedure}");
}

#[test]
fn gives_the_local_time_with_daylight_saving() {
    // 2026-12-04 08:30 UTC: winter in Paris, UTC+1.
    assert_eq!(
        local_datetime(jarvis_protocol::Timestamp::new(1_796_373_000_000), PARIS).unwrap(),
        "Friday 2026-12-04 09:30 (UTC+01:00)"
    );
    // 2026-07-14 12:00 UTC: summer in Paris, UTC+2.
    assert_eq!(
        local_datetime(jarvis_protocol::Timestamp::new(1_784_030_400_000), PARIS).unwrap(),
        "Tuesday 2026-07-14 14:00 (UTC+02:00)"
    );
    assert_eq!(
        local_datetime(jarvis_protocol::Timestamp::new(1_784_030_400_000), "UTC").unwrap(),
        "Tuesday 2026-07-14 12:00 (UTC+00:00)"
    );
}

#[test]
fn crosses_days_and_leap_days() {
    // 2000-02-29 12:34 UTC, a leap day.
    assert_eq!(
        local_datetime(jarvis_protocol::Timestamp::new(951_827_640_000), PARIS).unwrap(),
        "Tuesday 2000-02-29 13:34 (UTC+01:00)"
    );
    // 2024-12-31 23:59 UTC is already the new year in Paris.
    assert_eq!(
        local_datetime(jarvis_protocol::Timestamp::new(1_735_689_540_000), PARIS).unwrap(),
        "Wednesday 2025-01-01 00:59 (UTC+01:00)"
    );
}

#[test]
fn refuses_an_unknown_time_zone() {
    let err = local_datetime(
        jarvis_protocol::Timestamp::new(1_796_373_000_000),
        "Mars/Olympus",
    )
    .unwrap_err();
    assert!(
        err.starts_with("unknown time zone \"Mars/Olympus\""),
        "{err}"
    );
}
