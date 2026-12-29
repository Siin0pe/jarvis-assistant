use jarvis_protocol::{AlwaysOffer, Decision, PermissionReason, PluginId, ToolCall};
use serde_json::json;

use super::{
    CONNECTION_OWNER_PREFIX, HashMap, Lang, PlannedCall, ToolCallId, Value, invalid_call, word,
};

fn make_call(tool: &str, arguments: Value) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: PluginId::new(format!("{CONNECTION_OWNER_PREFIX}drive-1")),
        tool: tool.to_owned(),
        arguments,
        decision: Some(Decision::Ask),
        summary: None,
        label: None,
    }
}

fn worded(tool: &str, file: Option<&str>, arguments: Value, lang: Lang) -> (PlannedCall, String) {
    let mut calls = [PlannedCall {
        call: make_call(tool, arguments),
        summary: tool.to_owned(),
        read_only: false,
        reason: Some(PermissionReason::OnlineService),
        needs_validation: true,
        value: Some("raw".to_owned()),
        folder: None,
        always: AlwaysOffer::Tool,
        connection: None,
    }];
    let mut said = ["Utiliser un outil".to_owned()];
    let objects = file.map_or_else(HashMap::new, |name| {
        HashMap::from([(ToolCallId::new("c1"), name.to_owned())])
    });
    word(&mut calls, &mut said, &objects, lang);
    let ([call], [said]) = (calls, said);
    (call, said)
}

fn assert_refused_naming(tool: &str, cases: &[(Value, &str)]) {
    for (arguments, named) in cases {
        let Some(reason) = invalid_call(&make_call(tool, arguments.clone())) else {
            panic!("invalid {tool} {arguments} must be refused");
        };
        assert!(reason.contains(named), "{tool} {arguments}: {reason}");
    }
}

#[test]
fn create_file_shows_the_title_and_the_text() {
    let (call, said) = worded(
        "create_file",
        None,
        json!({
            "title": " Notes.txt ",
            "textContent": "Bonjour",
            "contentMimeType": " text/plain ",
        }),
        Lang::Fr,
    );
    assert_eq!(said, "Créer le fichier « Notes.txt »");
    assert_eq!(call.summary, said);
    assert_eq!(call.value.as_deref(), Some("Type : text/plain\n\nBonjour"));

    let (empty_optional, said) = worded(
        "create_file",
        None,
        json!({ "title": "Notes.txt", "textContent": "", "contentMimeType": "" }),
        Lang::En,
    );
    assert_eq!(said, "Create the file “Notes.txt”");
    assert_eq!(empty_optional.value, None);

    let (text_only, _) = worded(
        "create_file",
        None,
        json!({ "title": "Notes.txt", "textContent": "  keep spaces  " }),
        Lang::Fr,
    );
    assert_eq!(text_only.value.as_deref(), Some("  keep spaces  "));
}

#[test]
fn copy_file_names_the_file_and_optional_new_title_without_file_id() {
    let (renamed, said) = worded(
        "copy_file",
        Some("Contrat.pdf"),
        json!({ "fileId": "secret-id-42", "title": " Contrat v2.pdf " }),
        Lang::Fr,
    );
    assert_eq!(said, "Copier « Contrat.pdf » en « Contrat v2.pdf »");
    assert_eq!(renamed.value, None);
    assert!(!said.contains("secret-id-42"));

    let (same, said) = worded(
        "copy_file",
        Some("Contrat.pdf"),
        json!({ "fileId": "secret-id-42" }),
        Lang::En,
    );
    assert_eq!(said, "Copy “Contrat.pdf”");
    assert_eq!(same.value, None);
    assert_eq!(
        invalid_call(&make_call("copy_file", json!({ "fileId": " f1 " }))),
        None
    );
}

#[test]
fn update_file_names_the_file_new_name_and_description_without_file_id() {
    let (rename, said) = worded(
        "update_file",
        Some("Brouillon.txt"),
        json!({ "fileId": "id-7", "title": " Final.txt " }),
        Lang::Fr,
    );
    assert_eq!(said, "Renommer « Brouillon.txt » en « Final.txt »");
    assert_eq!(rename.value, None);

    let (full, said) = worded(
        "update_file",
        Some("Brouillon.txt"),
        json!({
            "fileId": "id-7",
            "title": "Final.txt",
            "description": "  Version relue  ",
            "starred": true,
        }),
        Lang::Fr,
    );
    assert_eq!(said, "Modifier « Brouillon.txt »");
    assert_eq!(
        full.value.as_deref(),
        Some("Nouveau nom : Final.txt\nDescription :   Version relue  \nFavori : oui")
    );
    assert!(!full.value.as_deref().unwrap().contains("id-7"));

    let (cleared_fr, _) = worded(
        "update_file",
        Some("Brouillon.txt"),
        json!({ "fileId": "id-7", "description": "" }),
        Lang::Fr,
    );
    assert_eq!(cleared_fr.value.as_deref(), Some("Description : (effacée)"));
    assert_eq!(
        invalid_call(&make_call(
            "update_file",
            json!({ "fileId": "id-7", "description": "" }),
        )),
        None
    );

    let (cleared_en, said_en) = worded(
        "update_file",
        Some("Brouillon.txt"),
        json!({ "fileId": "id-7", "description": "", "starred": false }),
        Lang::En,
    );
    assert_eq!(said_en, "Update “Brouillon.txt”");
    assert_eq!(
        cleared_en.value.as_deref(),
        Some("Description: (cleared)\nStarred: no")
    );
}

#[test]
fn share_file_names_file_recipient_and_role_in_words_without_file_id() {
    for (role, fr, en) in [
        ("reader", "lire", "view"),
        ("viewer", "lire", "view"),
        ("commenter", "commenter", "comment"),
        ("writer", "modifier", "edit"),
        (" EDITOR ", "modifier", "edit"),
    ] {
        let (call_fr, said_fr) = worded(
            "share_file",
            Some("Contrat.pdf"),
            json!({ "fileId": "id-9", "emailAddress": " alex@example.com ", "role": role }),
            Lang::Fr,
        );
        assert_eq!(
            said_fr,
            format!("Partager « Contrat.pdf » avec alex@example.com ({fr})")
        );
        let expected_fr = format!("Fichier : Contrat.pdf\nAvec : alex@example.com\nDroit : {fr}");
        assert_eq!(call_fr.value.as_deref(), Some(expected_fr.as_str()));
        assert!(!call_fr.value.as_deref().unwrap().contains("id-9"));

        let (_, said_en) = worded(
            "share_file",
            Some("Contrat.pdf"),
            json!({ "fileId": "id-9", "emailAddress": "alex@example.com", "role": role }),
            Lang::En,
        );
        assert_eq!(
            said_en,
            format!("Share “Contrat.pdf” with alex@example.com ({en})")
        );
    }
    assert_eq!(
        invalid_call(&make_call(
            "share_file",
            json!({ "fileId": "f1", "emailAddress": "alex@example.com", "role": "reader" }),
        )),
        None
    );
}

#[test]
fn trash_file_names_the_file_without_file_id() {
    let (call, said) = worded(
        "trash_file",
        Some("Ancien.pdf"),
        json!({ "fileId": "id-55" }),
        Lang::Fr,
    );
    assert_eq!(said, "Mettre « Ancien.pdf » à la corbeille");
    assert_eq!(call.summary, said);
    assert_eq!(call.value, None);
    assert!(!said.contains("id-55"));
    assert_eq!(
        invalid_call(&make_call("trash_file", json!({ "fileId": "id-55" }))),
        None
    );
}

#[test]
fn gmail_and_agenda_tools_are_left_unchanged() {
    let args = json!({ "to": ["alex@example.com"] });
    let (call, said) = worded("send_message", None, args.clone(), Lang::Fr);
    assert_eq!(said, "Utiliser un outil");
    assert_eq!(call.summary, "send_message");
    assert_eq!(call.value.as_deref(), Some("raw"));
    assert_eq!(invalid_call(&make_call("send_message", args)), None);
}

#[test]
fn third_party_create_file_is_left_unchanged() {
    for arguments in [
        json!({ "path": "README.md", "content": "hi" }),
        json!({ "title": "a", "parentId": "p1" }),
        json!({}),
    ] {
        let (other, said) = worded("create_file", None, arguments.clone(), Lang::Fr);
        assert_eq!(said, "Utiliser un outil", "{arguments}");
        assert_eq!(other.summary, "create_file", "{arguments}");
        assert_eq!(other.value.as_deref(), Some("raw"), "{arguments}");
        assert_eq!(invalid_call(&make_call("create_file", arguments)), None);
    }
}

#[test]
fn copy_file_refuses_wrong_type_null_empty_and_unknown_arguments() {
    assert_refused_naming(
        "copy_file",
        &[
            (json!({}), "fileId"),
            (json!({ "fileId": 42 }), "fileId"),
            (json!({ "fileId": null }), "fileId"),
            (json!({ "fileId": "" }), "fileId"),
            (json!({ "fileId": "   " }), "fileId"),
            (json!({ "fileId": "f1", "title": 42 }), "title"),
            (json!({ "fileId": "f1", "title": true }), "title"),
            (json!({ "fileId": "f1", "title": null }), "title"),
            (json!({ "fileId": "f1", "title": "" }), "title"),
            (json!({ "fileId": "f1", "title": "   " }), "title"),
            (json!({ "fileId": "f1", "parentId": "p1" }), "parentId"),
        ],
    );
    assert!(invalid_call(&make_call("copy_file", json!(42))).is_some());

    let (call, said) = worded(
        "copy_file",
        Some("Contrat.pdf"),
        json!({ "fileId": "f1", "title": 42 }),
        Lang::Fr,
    );
    assert_eq!(said, "Utiliser un outil");
    assert_eq!(call.summary, "copy_file");
}

#[test]
fn update_file_refuses_wrong_type_null_empty_and_unknown_arguments() {
    assert_refused_naming(
        "update_file",
        &[
            (json!({ "title": "x" }), "fileId"),
            (json!({ "fileId": 42, "title": "x" }), "fileId"),
            (json!({ "fileId": null, "title": "x" }), "fileId"),
            (json!({ "fileId": "", "title": "x" }), "fileId"),
            (json!({ "fileId": "   ", "title": "x" }), "fileId"),
            (json!({ "fileId": "f1", "title": 42 }), "title"),
            (json!({ "fileId": "f1", "title": null }), "title"),
            (json!({ "fileId": "f1", "title": "" }), "title"),
            (json!({ "fileId": "f1", "title": "   " }), "title"),
            (json!({ "fileId": "f1", "description": 42 }), "description"),
            (
                json!({ "fileId": "f1", "description": null }),
                "description",
            ),
            (json!({ "fileId": "f1", "starred": "true" }), "starred"),
            (json!({ "fileId": "f1", "starred": 1 }), "starred"),
            (json!({ "fileId": "f1", "starred": null }), "starred"),
            (
                json!({ "fileId": "f1", "title": "x", "parentId": "p1" }),
                "parentId",
            ),
        ],
    );
    assert!(invalid_call(&make_call("update_file", json!(null))).is_some());

    let (call, said) = worded(
        "update_file",
        Some("Budget.pdf"),
        json!({ "fileId": "f1", "title": 42 }),
        Lang::Fr,
    );
    assert_eq!(said, "Utiliser un outil");
    assert_eq!(call.summary, "update_file");
}

#[test]
fn update_file_without_any_change_is_refused() {
    let reason = invalid_call(&make_call("update_file", json!({ "fileId": "f1" })))
        .expect("no-op update_file must be refused");
    assert!(reason.contains("title"), "{reason}");

    let (call, said) = worded(
        "update_file",
        Some("Budget.pdf"),
        json!({ "fileId": "f1" }),
        Lang::Fr,
    );
    assert_eq!(said, "Utiliser un outil");
    assert_eq!(call.summary, "update_file");
}

#[test]
fn share_file_refuses_wrong_type_null_empty_bad_role_and_unknown_arguments() {
    let ok = |extra: Value| {
        let mut map = json!({
            "fileId": "f1",
            "emailAddress": "alex@example.com",
            "role": "reader",
        });
        if let (Some(base), Some(add)) = (map.as_object_mut(), extra.as_object()) {
            for (k, v) in add {
                base.insert(k.clone(), v.clone());
            }
        }
        map
    };
    assert_refused_naming(
        "share_file",
        &[
            (
                json!({ "emailAddress": "alex@example.com", "role": "reader" }),
                "fileId",
            ),
            (ok(json!({ "fileId": 42 })), "fileId"),
            (ok(json!({ "fileId": null })), "fileId"),
            (ok(json!({ "fileId": "" })), "fileId"),
            (json!({ "fileId": "f1", "role": "reader" }), "emailAddress"),
            (ok(json!({ "emailAddress": 42 })), "emailAddress"),
            (ok(json!({ "emailAddress": null })), "emailAddress"),
            (ok(json!({ "emailAddress": "" })), "emailAddress"),
            (ok(json!({ "emailAddress": "   " })), "emailAddress"),
            (
                json!({ "fileId": "f1", "emailAddress": "alex@example.com" }),
                "role",
            ),
            (ok(json!({ "role": 42 })), "role"),
            (ok(json!({ "role": null })), "role"),
            (ok(json!({ "role": "" })), "role"),
            (ok(json!({ "role": "owner" })), "role"),
            (
                ok(json!({ "permissionId": "anyoneWithLink" })),
                "permissionId",
            ),
        ],
    );
    assert!(invalid_call(&make_call("share_file", json!([]))).is_some());
}

#[test]
fn trash_file_refuses_wrong_type_null_empty_and_unknown_arguments() {
    assert_refused_naming(
        "trash_file",
        &[
            (json!({}), "fileId"),
            (json!({ "fileId": 42 }), "fileId"),
            (json!({ "fileId": null }), "fileId"),
            (json!({ "fileId": "" }), "fileId"),
            (json!({ "fileId": "   " }), "fileId"),
            (json!({ "fileId": "f1", "permanent": true }), "permanent"),
        ],
    );
    assert!(invalid_call(&make_call("trash_file", json!("f1"))).is_some());
}

#[test]
fn mistyped_create_file_is_never_refused_and_lists_its_raw_values() {
    for (arguments, expected_value) in [
        (
            json!({ "title": "Notes.txt", "textContent": 42 }),
            "textContent : 42\ntitle : Notes.txt",
        ),
        (
            json!({ "title": "Notes.txt", "textContent": null }),
            "textContent : null\ntitle : Notes.txt",
        ),
        (
            json!({ "title": "Notes.txt", "contentMimeType": 99 }),
            "contentMimeType : 99\ntitle : Notes.txt",
        ),
        (
            json!({ "title": "Notes.txt", "contentMimeType": null }),
            "contentMimeType : null\ntitle : Notes.txt",
        ),
        (json!({ "title": 42 }), "title : 42"),
        (json!({ "title": null }), "title : null"),
        (json!({ "title": "" }), "title : "),
        (json!({ "textContent": "Bonjour" }), "textContent : Bonjour"),
    ] {
        assert_eq!(
            invalid_call(&make_call("create_file", arguments.clone())),
            None,
            "{arguments}"
        );
        let (call_fr, said_fr) = worded("create_file", None, arguments.clone(), Lang::Fr);
        assert_eq!(said_fr, "Créer un fichier", "{arguments}");
        assert_eq!(call_fr.summary, said_fr, "{arguments}");
        assert_eq!(
            call_fr.value.as_deref(),
            Some(expected_value),
            "{arguments}"
        );

        let (call_en, said_en) = worded("create_file", None, arguments.clone(), Lang::En);
        assert_eq!(said_en, "Create a file", "{arguments}");
        // English writes no space before the colon.
        let expected_en = expected_value.replace(" : ", ": ");
        assert_eq!(
            call_en.value.as_deref(),
            Some(expected_en.as_str()),
            "{arguments}"
        );
    }
}
