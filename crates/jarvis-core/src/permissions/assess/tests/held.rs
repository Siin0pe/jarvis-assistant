//! The protected folders a call takes along, named on its card.

use super::{
    Lang, PathBuf, Paths, PermissionReason, ToolCall, ToolPolicy, assess_in, assess_in_lang,
    delete, delete_policy, json, planned, settings, summary,
};

#[test]
fn the_card_of_a_deleted_parent_names_the_protected_folder_that_goes_with_it() {
    let off = settings(&[]);
    let one = [PathBuf::from("/home/me/.ssh")];
    let planned = planned(assess_in(
        delete("/home/me"),
        &delete_policy(),
        &off,
        &one,
        &Paths,
    ));
    assert_eq!(
        planned.summary,
        "Supprimer /home/me (contient le dossier protégé /home/me/.ssh)"
    );
    assert_eq!(
        planned.call.summary.as_deref(),
        Some(planned.summary.as_str())
    );
    assert_eq!(planned.reason, Some(PermissionReason::ProtectedFolder));

    let two = [
        PathBuf::from("/home/me/.ssh"),
        PathBuf::from("/home/me/docs"),
        PathBuf::from("/elsewhere"),
    ];
    let planned = self::planned(assess_in(
        delete("/home/me"),
        &delete_policy(),
        &off,
        &two,
        &Paths,
    ));
    assert_eq!(
        planned.summary,
        "Supprimer /home/me (contient les dossiers protégés /home/me/.ssh, /home/me/docs)"
    );
    // A path inside a protected folder is asked without the sentence: it
    // holds none.
    let inside = self::planned(assess_in(
        delete("/home/me/.ssh/key"),
        &delete_policy(),
        &off,
        &two,
        &Paths,
    ));
    assert_eq!(inside.summary, "Supprimer /home/me/.ssh/key");
}

#[test]
fn the_summary_is_in_the_turn_s_language() {
    let off = settings(&[]);
    let one = [PathBuf::from("/home/me/.ssh")];
    let planned = planned(assess_in_lang(
        Lang::En,
        delete("/home/me"),
        &delete_policy(),
        &off,
        &one,
        &Paths,
    ));
    assert_eq!(
        planned.summary,
        "Delete /home/me (holds the protected folder /home/me/.ssh)"
    );
    assert_eq!(
        planned.call.summary.as_deref(),
        Some(planned.summary.as_str())
    );
}

#[test]
fn a_protected_folder_held_by_two_paths_is_named_once() {
    let off = settings(&[]);
    let protected = [PathBuf::from("/home/me/.ssh")];
    let policy = ToolPolicy {
        name: "files.move".to_owned(),
        summary: Some(summary(
            "Move {/from} to {/to}",
            "Déplacer {/from} vers {/to}",
        )),
        paths: vec!["/from".to_owned(), "/to".to_owned()],
        ..delete_policy()
    };
    let call = ToolCall {
        tool: "files.move".to_owned(),
        arguments: json!({ "from": "/home", "to": "/home/me" }),
        ..delete("/unused")
    };
    let planned = planned(assess_in(call, &policy, &off, &protected, &Paths));
    assert_eq!(
        planned.summary,
        "Déplacer /home vers /home/me (contient le dossier protégé /home/me/.ssh)"
    );
}
