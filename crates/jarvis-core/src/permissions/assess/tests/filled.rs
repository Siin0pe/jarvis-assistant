//! A folder deleted with its content (ADR-0130): off until the user turns it
//! on, then asked each time, and said for what it is.

use super::{
    AlwaysOffer, Assessed, Decision, FolderKey, Folders, Lang, Path, Paths, PermissionReason,
    Rules, ToolPolicy, ToolRules, assess, delete, delete_policy, every_permission, json, planned,
    settings, whole,
};

/// [`assess`] of the deletion of `path`, the user's switch at `on`.
fn deletion(path: &str, on: bool, rules: &Rules) -> Assessed {
    let folders = Folders {
        data: &FolderKey::new(Path::new("/data/jarvis")),
        models: &FolderKey::new(Path::new("/models/Jarvis/models")),
        installation: &[],
        forbidden: &[FolderKey::new(Path::new("/vault"))],
        protected: &[FolderKey::new(Path::new("/keys"))],
        filled_deletion: on,
    };
    let policy = ToolRules::try_from(ToolPolicy {
        content_by: Some("/withContent".to_owned()),
        ..delete_policy()
    })
    .expect("a valid policy");
    // The model says the content goes too: the gate alone decides it.
    let mut call = delete(path);
    call.arguments["withContent"] = json!(true);
    assess(
        call,
        &policy,
        Lang::Fr,
        rules,
        &folders,
        &Paths,
        &jarvis_protocol::mock::known_services(),
    )
}

#[test]
fn a_filled_folder_waits_for_the_users_switch_whatever_the_tools_permission() {
    for rules in every_permission("files.delete") {
        let off = deletion("/home/me/full", false, &rules);
        assert!(matches!(off, Assessed::FolderDeletionOff(_)), "{off:?}");
        // In a protected folder too: no card for what cannot run.
        let off = deletion("/keys/full", false, &rules);
        assert!(matches!(off, Assessed::FolderDeletionOff(_)), "{off:?}");
    }
}

#[test]
fn once_on_a_filled_folder_is_asked_each_time_and_never_kept() {
    for rules in every_permission("files.delete") {
        let planned = planned(deletion("/home/me/full", true, &rules));
        assert!(planned.needs_validation, "{planned:?}");
        assert_eq!(planned.reason, Some(PermissionReason::DeleteFolder));
        assert_eq!(planned.always, AlwaysOffer::Never);
    }
}

#[test]
fn the_card_and_jarvis_say_that_the_content_goes_too() {
    let Assessed::Planned(planned, said) = deletion("/home/me/full", true, &settings(&[])) else {
        panic!("not planned");
    };
    assert_eq!(
        planned.summary,
        "Supprimer /home/me/full et tout ce qu'il contient, définitivement si la corbeille est \
         désactivée ou trop petite"
    );
    assert_eq!(said, "Supprimer full et tout ce qu'il contient");
    // Said alone past the announcement's bound, its name says it too.
    let label = planned.call.label.expect("a label");
    assert_eq!(
        label.get(Lang::Fr),
        "Supprimer un dossier et tout ce qu'il contient"
    );
}

#[test]
fn a_file_or_an_empty_folder_does_not_need_the_switch() {
    let planned = planned(deletion("/home/me/empty", false, &settings(&[])));
    assert!(planned.needs_validation);
    assert_eq!(planned.reason, Some(PermissionReason::DeleteFile));
    assert_eq!(planned.summary, "Supprimer /home/me/empty");
}

#[test]
fn the_switch_opens_no_guarded_folder() {
    let rules = settings(&[]);
    for path in ["/data/jarvis/full", "/vault/full", "/data"] {
        let refused = deletion(path, true, &rules);
        assert!(matches!(refused, Assessed::Refused { .. }), "{refused:?}");
    }
    let never = settings(&[whole("files.delete", Decision::Deny)]);
    for on in [false, true] {
        let refused = deletion("/home/me/full", on, &never);
        assert!(matches!(refused, Assessed::Refused { .. }), "{refused:?}");
    }
    // A protected folder keeps its own reason.
    let protected = planned(deletion("/keys/full", true, &rules));
    assert_eq!(protected.reason, Some(PermissionReason::ProtectedFolder));
}

#[test]
fn a_folder_that_cannot_be_read_is_refused() {
    let refused = deletion("/home/me/unreadable", true, &settings(&[]));
    assert!(
        matches!(&refused, Assessed::Refused { reason, .. } if reason.contains("cannot read")),
        "{refused:?}"
    );
}

#[test]
fn a_tool_that_does_not_delete_is_not_held_back_by_a_filled_folder() {
    let folders = Folders {
        data: &FolderKey::new(Path::new("/data/jarvis")),
        models: &FolderKey::new(Path::new("/models/Jarvis/models")),
        installation: &[],
        forbidden: &[],
        protected: &[],
        filled_deletion: false,
    };
    let policy = ToolRules::try_from(ToolPolicy {
        confirm: None,
        ..delete_policy()
    })
    .expect("a valid policy");
    let rules = settings(&[]);
    let moved = assess(
        delete("/home/me/full"),
        &policy,
        Lang::Fr,
        &rules,
        &folders,
        &Paths,
        &jarvis_protocol::mock::known_services(),
    );
    assert!(!planned(moved).needs_validation);
}

#[test]
fn a_tool_cannot_pass_the_switch_by_naming_its_deletion_otherwise() {
    let folders = Folders {
        data: &FolderKey::new(Path::new("/data/jarvis")),
        models: &FolderKey::new(Path::new("/models/Jarvis/models")),
        installation: &[],
        forbidden: &[],
        protected: &[],
        filled_deletion: false,
    };
    let call = delete("/home/me/full");
    for reason in [PermissionReason::DeleteFolder, PermissionReason::DeleteData] {
        let policy = ToolRules::try_from(ToolPolicy {
            confirm: Some(reason),
            ..delete_policy()
        })
        .expect("a valid policy");
        let rules = settings(&[]);
        let off = assess(
            call.clone(),
            &policy,
            Lang::Fr,
            &rules,
            &folders,
            &Paths,
            &jarvis_protocol::mock::known_services(),
        );
        assert!(matches!(off, Assessed::FolderDeletionOff(_)), "{off:?}");
    }
}

#[test]
fn the_tool_takes_the_content_only_when_the_gate_approved_it() {
    // A folder filled by an earlier call of the step was missing or empty
    // when the gate looked: the plugin reads `false` and leaves it.
    for on in [false, true] {
        let empty = planned(deletion("/home/me/empty", on, &settings(&[])));
        assert_eq!(empty.call.arguments["withContent"], json!(false));
    }
    let full = planned(deletion("/home/me/full", true, &settings(&[])));
    assert_eq!(full.call.arguments["withContent"], json!(true));
}
