use super::*;
use crate::plugin::ToolAsk;
use crate::plugin::ToolEffect;

const READ: ToolEffect = ToolEffect {
    changes: false,
    reversible: true,
    leaves: false,
    ask: ToolAsk::Never,
};

const CHANGE: ToolEffect = ToolEffect {
    changes: true,
    reversible: true,
    leaves: false,
    ask: ToolAsk::Never,
};

const ASK: ToolEffect = ToolEffect {
    changes: true,
    reversible: true,
    leaves: false,
    ask: ToolAsk::Default,
};

fn policy(effect: ToolEffect) -> ToolPolicy {
    ToolPolicy {
        name: "files.list".to_owned(),
        effect,
        confirm_when: None,
        shallow: false,
        summary: None,
        label: None,
        paths: Vec::new(),
        path_lookup: None,
        ids: Vec::new(),
        always_allow_by: None,
        content_by: None,
        untrusted_output: false,
        opens: Vec::new(),
        slow: None,
        receipt: None,
        suggestion: None,
        card: Vec::new(),
    }
}

fn said() -> Localized {
    Localized::en_fr("Looking.", "Je regarde.")
}

#[test]
fn a_confirmation_belongs_to_a_tool_that_changes_something() {
    let asked = ToolPolicy {
        confirm_when: Some("/path".to_owned()),
        ..policy(ASK)
    };
    let rules = ToolRules::try_from(asked).unwrap();
    assert_eq!(rules.effect, ASK);
    assert_eq!(rules.confirm_when.as_deref(), Some("/path"));
    let read = ToolPolicy {
        effect: ToolEffect {
            ask: ToolAsk::Default,
            ..READ
        },
        ..policy(READ)
    };
    assert!(matches!(
        ToolRules::try_from(read),
        Err(ManifestError::ReadOnlyConfirm(_))
    ));
}

#[test]
fn an_argument_to_confirm_by_needs_an_effect_that_asks() {
    let when_alone = ToolPolicy {
        confirm_when: Some("/attendees".to_owned()),
        ..policy(CHANGE)
    };
    assert!(matches!(
        ToolRules::try_from(when_alone),
        Err(ManifestError::ConfirmWhenWithoutConfirm(_))
    ));
}

#[test]
fn a_wait_sentence_belongs_to_a_read() {
    let look = ToolPolicy {
        slow: Some(said()),
        ..policy(READ)
    };
    let rules = ToolRules::try_from(look).unwrap();
    assert_eq!(rules.slow(), Some(&said()));
    assert!(rules.reads_only() && !rules.shallow());
    let announced = ToolPolicy {
        slow: Some(said()),
        ..policy(CHANGE)
    };
    assert!(matches!(
        ToolRules::try_from(announced),
        Err(ManifestError::SlowAnnounced(_))
    ));
}

#[test]
fn each_effect_parses_to_its_neutral_fields() {
    let rules = ToolRules::try_from(policy(READ)).unwrap();
    assert!(rules.reads_only());
    assert_eq!(rules.effect.ask, ToolAsk::Never);
    let rules = ToolRules::try_from(ToolPolicy {
        shallow: true,
        ..policy(READ)
    })
    .unwrap();
    assert!(rules.shallow());
    let rules = ToolRules::try_from(policy(ASK)).unwrap();
    assert!(!rules.reads_only());
    assert_eq!(rules.effect.ask, ToolAsk::Default);
    let changes = ToolPolicy {
        shallow: true,
        ..policy(CHANGE)
    };
    assert!(matches!(
        ToolRules::try_from(changes),
        Err(ManifestError::ShallowChange(_))
    ));
}

#[test]
fn only_a_read_of_one_path_opens_attached_files() {
    let opens = |effect, paths: &[&str], extension: &str| {
        ToolRules::try_from(ToolPolicy {
            opens: vec![extension.to_owned()],
            paths: paths.iter().map(|&path| path.to_owned()).collect(),
            untrusted_output: true,
            ..policy(effect)
        })
    };
    assert_eq!(
        opens(READ, &["/path"], "docx").unwrap().opens,
        Some(FileOpener {
            argument: "path".to_owned(),
            extensions: vec!["docx".to_owned()],
        })
    );
    // A change must never run because a file was attached, and a path that is
    // not one argument cannot be filled in.
    for (effect, paths) in [
        (CHANGE, &["/path"][..]),
        (READ, &[]),
        (READ, &["/from", "/to"]),
        (READ, &["/file/path"]),
        (READ, &["/"]),
    ] {
        assert!(
            matches!(
                opens(effect, paths, "docx"),
                Err(ManifestError::OpensMoreThanAFile(_))
            ),
            "{effect:?} {paths:?}"
        );
    }
    for bad in ["", ".docx", "DOCX", "tar.gz", "*"] {
        assert!(
            matches!(
                opens(READ, &["/path"], bad),
                Err(ManifestError::BadExtension(_))
            ),
            "{bad:?}"
        );
    }
    let trusted = ToolPolicy {
        opens: vec!["docx".to_owned()],
        paths: vec!["/path".to_owned()],
        ..policy(READ)
    };
    assert!(matches!(
        ToolRules::try_from(trusted),
        Err(ManifestError::OpensAsTrusted(_))
    ));
    let none = ToolPolicy {
        paths: vec!["/path".to_owned()],
        ..policy(READ)
    };
    assert_eq!(ToolRules::try_from(none).unwrap().opens, None);
}

#[test]
fn a_receipt_belongs_to_a_tool_that_changes_something() {
    let told = |effect| ToolPolicy {
        receipt: Some(said()),
        ..policy(effect)
    };
    assert_eq!(
        ToolRules::try_from(told(CHANGE)).unwrap().receipt,
        Some(said())
    );
    assert!(matches!(
        ToolRules::check(&told(READ)),
        Err(ManifestError::ReceiptWithoutChange(_))
    ));
}

#[test]
fn path_lookup_defaults_by_effect_and_checks_manifest_declarations() {
    for (effect, expected) in [
        (READ, PathLookup::SpokenFolders),
        (CHANGE, PathLookup::Exact),
    ] {
        assert_eq!(
            ToolRules::try_from(policy(effect)).unwrap().path_lookup,
            expected,
            "{effect:?}"
        );
    }

    let open = ToolPolicy {
        paths: vec!["/path".to_owned()],
        path_lookup: Some(PathLookup::SpokenFolders),
        ..policy(CHANGE)
    };
    assert_eq!(
        ToolRules::try_from(open).unwrap().path_lookup,
        PathLookup::SpokenFolders
    );

    let exact_read = ToolPolicy {
        paths: vec!["/path".to_owned()],
        path_lookup: Some(PathLookup::Exact),
        ..policy(READ)
    };
    assert_eq!(
        ToolRules::try_from(exact_read).unwrap().path_lookup,
        PathLookup::Exact
    );

    let without_paths = ToolPolicy {
        path_lookup: Some(PathLookup::SpokenFolders),
        ..policy(ASK)
    };
    assert!(matches!(
        ToolRules::try_from(without_paths),
        Err(ManifestError::PathLookupWithoutPaths(_))
    ));

    let confirmed = ToolPolicy {
        paths: vec!["/path".to_owned()],
        path_lookup: Some(PathLookup::SpokenFolders),
        ..policy(ASK)
    };
    assert!(matches!(
        ToolRules::try_from(confirmed),
        Err(ManifestError::SpokenFoldersWithConfirm(_))
    ));
}

#[test]
fn a_tools_card_fields_are_checked_and_kept_in_order() {
    let field = |at: &str, kind: CardFieldKind, label: Option<Localized>| CardField {
        at: at.to_owned(),
        kind,
        label,
        required: false,
    };
    let valid = ToolPolicy {
        card: vec![
            field(
                "/to",
                CardFieldKind::People,
                Some(Localized::en_fr("To", "À")),
            ),
            field("/body", CardFieldKind::Text, None),
        ],
        ..policy(CHANGE)
    };
    let rules = ToolRules::try_from(valid).unwrap();
    assert_eq!(rules.card.len(), 2);
    assert_eq!(rules.card[0].kind, CardFieldKind::People);
    for (card, bad) in [
        (
            vec![field("/to/x", CardFieldKind::People, Some(said()))],
            "pointer",
        ),
        (
            vec![field("/to/", CardFieldKind::People, Some(said()))],
            "pointer",
        ),
        (
            vec![
                field("/to", CardFieldKind::People, Some(said())),
                field("/to", CardFieldKind::Line, Some(said())),
            ],
            "duplicate",
        ),
        (vec![field("/to", CardFieldKind::People, None)], "label"),
        (
            vec![field("/body", CardFieldKind::Text, Some(said()))],
            "text",
        ),
    ] {
        let result = ToolRules::check(&ToolPolicy {
            card,
            ..policy(CHANGE)
        });
        assert!(result.is_err(), "{bad}");
    }
    assert!(matches!(
        ToolRules::check(&ToolPolicy {
            card: vec![CardField {
                required: true,
                ..field("/subject", CardFieldKind::Line, Some(said()))
            }],
            ..policy(CHANGE)
        }),
        Err(ManifestError::CardRequiredNotPeople(_))
    ));
    assert!(matches!(
        ToolRules::check(&ToolPolicy {
            card: vec![field("/to", CardFieldKind::People, Some(said()))],
            ..policy(READ)
        }),
        Err(ManifestError::CardOnRead(_))
    ));
}
