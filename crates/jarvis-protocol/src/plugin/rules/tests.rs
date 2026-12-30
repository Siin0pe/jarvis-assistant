use super::*;
use crate::PermissionReason::DeleteFile;

fn policy(access: ToolAccess) -> ToolPolicy {
    ToolPolicy {
        name: "files.list".to_owned(),
        confirm: None,
        confirm_when: None,
        access,
        summary: None,
        label: None,
        paths: Vec::new(),
        path_lookup: None,
        ids: Vec::new(),
        always_allow_by: None,
        content_by: None,
        untrusted_output: false,
        hears_request: false,
        mail: None,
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
        confirm: Some(DeleteFile),
        confirm_when: Some("/path".to_owned()),
        ..policy(ToolAccess::Changes)
    };
    let rules = ToolRules::try_from(asked).unwrap();
    assert_eq!(
        rules.effect.confirmation(),
        Some(&ToolConfirmation {
            reason: DeleteFile,
            when: Some("/path".to_owned()),
        })
    );
    for access in [ToolAccess::Reads, ToolAccess::ReadsShallow] {
        let read = ToolPolicy {
            confirm: Some(DeleteFile),
            ..policy(access)
        };
        assert!(matches!(
            ToolRules::try_from(read),
            Err(ManifestError::ReadOnlyConfirm(_))
        ));
    }
    let search = ToolPolicy {
        confirm: Some(DeleteFile),
        ..policy(ToolAccess::ChangesNothing)
    };
    assert!(matches!(
        ToolRules::try_from(search),
        Err(ManifestError::ChangesNothingBeside(_))
    ));
}

#[test]
fn an_argument_to_confirm_by_needs_a_reason() {
    let when_alone = ToolPolicy {
        confirm_when: Some("/attendees".to_owned()),
        ..policy(ToolAccess::Changes)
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
        ..policy(ToolAccess::Reads)
    };
    let rules = ToolRules::try_from(look).unwrap();
    assert_eq!(rules.effect.slow(), Some(&said()));
    assert!(rules.effect.reads_only() && !rules.effect.shallow());
    for access in [ToolAccess::ChangesNothing, ToolAccess::Changes] {
        let announced = ToolPolicy {
            slow: Some(said()),
            ..policy(access)
        };
        assert!(matches!(
            ToolRules::try_from(announced),
            Err(ManifestError::SlowAnnounced(_))
        ));
    }
}

#[test]
fn each_access_becomes_its_effect() {
    let effect = |access| ToolRules::try_from(policy(access)).unwrap().effect;
    assert_eq!(effect(ToolAccess::Reads), ToolEffect::Reads { slow: None });
    assert_eq!(
        effect(ToolAccess::ReadsShallow),
        ToolEffect::ReadsShallow { slow: None }
    );
    assert_eq!(
        effect(ToolAccess::ChangesNothing),
        ToolEffect::ChangesNothing
    );
    assert_eq!(
        effect(ToolAccess::Changes),
        ToolEffect::Changes {
            confirm: None,
            receipt: None
        }
    );
    assert!(effect(ToolAccess::ReadsShallow).shallow());
}

#[test]
fn only_a_read_of_one_path_opens_attached_files() {
    let opens = |access, paths: &[&str], extension: &str| {
        ToolRules::try_from(ToolPolicy {
            opens: vec![extension.to_owned()],
            paths: paths.iter().map(|&path| path.to_owned()).collect(),
            untrusted_output: true,
            ..policy(access)
        })
    };
    assert_eq!(
        opens(ToolAccess::Reads, &["/path"], "docx").unwrap().opens,
        Some(FileOpener {
            argument: "path".to_owned(),
            extensions: vec!["docx".to_owned()],
        })
    );
    // A change must never run because a file was attached, and a path that is
    // not one argument cannot be filled in.
    for (access, paths) in [
        (ToolAccess::Changes, &["/path"][..]),
        (ToolAccess::ChangesNothing, &["/path"]),
        (ToolAccess::Reads, &[]),
        (ToolAccess::Reads, &["/from", "/to"]),
        (ToolAccess::Reads, &["/file/path"]),
        (ToolAccess::Reads, &["/"]),
    ] {
        assert!(
            matches!(
                opens(access, paths, "docx"),
                Err(ManifestError::OpensMoreThanAFile(_))
            ),
            "{access:?} {paths:?}"
        );
    }
    for bad in ["", ".docx", "DOCX", "tar.gz", "*"] {
        assert!(
            matches!(
                opens(ToolAccess::Reads, &["/path"], bad),
                Err(ManifestError::BadExtension(_))
            ),
            "{bad:?}"
        );
    }
    let trusted = ToolPolicy {
        opens: vec!["docx".to_owned()],
        paths: vec!["/path".to_owned()],
        ..policy(ToolAccess::Reads)
    };
    assert!(matches!(
        ToolRules::try_from(trusted),
        Err(ManifestError::OpensAsTrusted(_))
    ));
    let none = ToolPolicy {
        paths: vec!["/path".to_owned()],
        ..policy(ToolAccess::Reads)
    };
    assert_eq!(ToolRules::try_from(none).unwrap().opens, None);
}

#[test]
fn a_receipt_belongs_to_a_tool_that_changes_something() {
    let told = |access| ToolPolicy {
        receipt: Some(said()),
        ..policy(access)
    };
    assert_eq!(
        ToolRules::try_from(told(ToolAccess::Changes))
            .unwrap()
            .effect,
        ToolEffect::Changes {
            confirm: None,
            receipt: Some(said()),
        }
    );
    for access in [
        ToolAccess::Reads,
        ToolAccess::ReadsShallow,
        ToolAccess::ChangesNothing,
    ] {
        assert!(matches!(
            ToolRules::check(&told(access)),
            Err(ManifestError::ReceiptWithoutChange(_))
        ));
    }
}

#[test]
fn hears_request_is_carried_into_the_parsed_rules() {
    let heard = ToolPolicy {
        hears_request: true,
        ..policy(ToolAccess::Reads)
    };
    assert!(ToolRules::try_from(heard).unwrap().hears_request);
    assert!(
        !ToolRules::try_from(policy(ToolAccess::Changes))
            .unwrap()
            .hears_request
    );
}

#[test]
fn path_lookup_defaults_by_access_and_checks_manifest_declarations() {
    for (access, expected) in [
        (ToolAccess::Reads, PathLookup::SpokenFolders),
        (ToolAccess::ReadsShallow, PathLookup::SpokenFolders),
        (ToolAccess::ChangesNothing, PathLookup::SpokenFolders),
        (ToolAccess::Changes, PathLookup::Exact),
    ] {
        assert_eq!(
            ToolRules::try_from(policy(access)).unwrap().path_lookup,
            expected,
            "{access:?}"
        );
    }

    let open = ToolPolicy {
        paths: vec!["/path".to_owned()],
        path_lookup: Some(PathLookup::SpokenFolders),
        ..policy(ToolAccess::Changes)
    };
    assert_eq!(
        ToolRules::try_from(open).unwrap().path_lookup,
        PathLookup::SpokenFolders
    );

    let exact_read = ToolPolicy {
        paths: vec!["/path".to_owned()],
        path_lookup: Some(PathLookup::Exact),
        ..policy(ToolAccess::Reads)
    };
    assert_eq!(
        ToolRules::try_from(exact_read).unwrap().path_lookup,
        PathLookup::Exact
    );

    let without_paths = ToolPolicy {
        path_lookup: Some(PathLookup::SpokenFolders),
        ..policy(ToolAccess::Changes)
    };
    assert!(matches!(
        ToolRules::try_from(without_paths),
        Err(ManifestError::PathLookupWithoutPaths(_))
    ));

    let confirmed = ToolPolicy {
        confirm: Some(DeleteFile),
        paths: vec!["/path".to_owned()],
        path_lookup: Some(PathLookup::SpokenFolders),
        ..policy(ToolAccess::Changes)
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
        ..policy(ToolAccess::Changes)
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
            ..policy(ToolAccess::Changes)
        });
        assert!(result.is_err(), "{bad}");
    }
    assert!(matches!(
        ToolRules::check(&ToolPolicy {
            card: vec![field("/to", CardFieldKind::People, Some(said()))],
            ..policy(ToolAccess::Reads)
        }),
        Err(ManifestError::CardOnRead(_))
    ));
}
