use jarvis_protocol::{
    CORE_PLUGIN, CatalogueId, Localized, PathLookup, PluginManifest, ToolAsk, ToolEffect,
};
use serde_json::json;

use super::*;
use crate::permissions::assess::core_policy;
use crate::permissions::test_support::call;
use ToolOutcome::{Done, Failed, Refused};

fn receipt(
    call: &ToolCall,
    rules: &ToolRules,
    outcome: ToolOutcome,
    name: Option<&str>,
    lang: Lang,
) -> Option<String> {
    super::receipt(
        call,
        rules,
        outcome,
        name,
        lang,
        &jarvis_protocol::mock::known_services(),
    )
}

const CHANGE: ToolEffect = ToolEffect {
    changes: true,
    reversible: true,
    leaves: false,
    ask: ToolAsk::Never,
};

const READ: ToolEffect = ToolEffect {
    changes: false,
    reversible: true,
    leaves: false,
    ask: ToolAsk::Never,
};

const ONLINE: ToolEffect = ToolEffect {
    changes: true,
    reversible: true,
    leaves: true,
    ask: ToolAsk::Default,
};

const EACH_TIME: ToolEffect = ToolEffect {
    changes: true,
    reversible: false,
    leaves: true,
    ask: ToolAsk::EachTime,
};

/// `reminders.cancel` as its manifest describes it.
fn cancel() -> ToolRules {
    ToolRules {
        effect: CHANGE,
        shallow: false,
        slow: None,
        receipt: Some(Localized::en_fr("Reminder cancelled", "Rappel annulé")),
        confirm_when: None,
        summary: None,
        label: Some(ToolLabel::en_fr("Cancel a reminder", "Annuler un rappel")),
        paths: Vec::new(),
        path_lookup: PathLookup::Exact,
        ids: vec!["/id".to_owned()],
        always_allow_by: None,
        content_by: None,
        untrusted_output: false,
        opens: None,
        card: Vec::new(),
    }
}

/// A `reminders.cancel` whose card named the reminder.
fn reviewed() -> ToolCall {
    ToolCall {
        summary: Some("Annuler un rappel : « garage »".to_owned()),
        ..call("jarvis.reminders", "reminders.cancel")
    }
}

#[test]
fn a_success_says_what_was_done_and_to_what() {
    let said = |name, lang| receipt(&reviewed(), &cancel(), Done, name, lang);
    assert_eq!(
        said(Some("garage"), Lang::Fr).as_deref(),
        Some("Rappel annulé : « garage »")
    );
    assert_eq!(
        said(Some("garage"), Lang::En).as_deref(),
        Some("Reminder cancelled: “garage”")
    );
    assert_eq!(said(None, Lang::Fr).as_deref(), Some("Rappel annulé"));
}

#[test]
fn a_failure_or_a_refusal_names_the_step_never_what_was_done() {
    for outcome in [Failed, Refused] {
        assert_eq!(
            receipt(&reviewed(), &cancel(), outcome, Some("garage"), Lang::Fr).as_deref(),
            Some("Annuler un rappel : « garage »"),
            "{outcome:?}"
        );
    }
}

#[test]
fn a_tool_that_changes_nothing_has_no_receipt() {
    let rules = ToolRules {
        effect: READ,
        ..cancel()
    };
    for outcome in [Done, Failed, Refused] {
        assert_eq!(receipt(&reviewed(), &rules, outcome, None, Lang::Fr), None);
    }
}

#[test]
fn a_tool_with_no_receipt_of_its_own_says_its_step_and_never_its_name() {
    let mut rules = cancel();
    rules.effect = CHANGE;
    rules.receipt = None;
    let said = |call: &ToolCall, rules: &ToolRules| {
        receipt(call, rules, Done, None, Lang::Fr).expect("a receipt")
    };
    assert_eq!(
        said(&reviewed(), &rules),
        "Fait : Annuler un rappel : « garage »"
    );
    // The gate's summary of a tool with no template is the tool's name.
    let named = ToolCall {
        summary: Some("reminders.cancel".to_owned()),
        ..reviewed()
    };
    assert_eq!(said(&named, &rules), "Fait : Annuler un rappel");
    rules.label = None;
    assert_eq!(said(&named, &rules), "Fait : Une action");
}

#[test]
fn a_file_is_said_by_its_name() {
    let mut rules = cancel();
    rules.paths = vec!["/path".to_owned()];
    rules.effect = CHANGE;
    rules.receipt = Some(Localized::en_fr("Deleted: {/path}", "Supprimé : {/path}"));
    let mut deleted = call("jarvis.files", "files.delete");
    deleted.arguments = json!({ "path": r"C:\Users\me\Documents\a.txt" });
    assert_eq!(
        receipt(&deleted, &rules, Done, None, Lang::Fr).as_deref(),
        Some("Supprimé : a.txt")
    );
}

#[test]
fn a_folder_deleted_with_its_content_says_so() {
    let mut rules = cancel();
    rules.paths = vec!["/path".to_owned()];
    rules.content_by = Some("/withContent".to_owned());
    rules.summary = Some(Localized::en_fr("Delete {/path}", "Supprimer {/path}"));
    rules.effect = CHANGE;
    rules.receipt = Some(Localized::en_fr("Deleted: {/path}", "Supprimé : {/path}"));
    let mut deleted = call("jarvis.files", "files.delete");
    for (content, outcome, said) in [
        (true, Done, "Supprimé : Vacances et tout ce qu'il contient"),
        (true, Failed, "Supprimer Vacances et tout ce qu'il contient"),
        (false, Done, "Supprimé : Vacances"),
    ] {
        deleted.arguments =
            json!({ "path": r"C:\Users\me\Documents\Vacances", "withContent": content });
        assert_eq!(
            receipt(&deleted, &rules, outcome, None, Lang::Fr).as_deref(),
            Some(said)
        );
    }
}

#[test]
fn each_core_tool_that_changes_something_words_its_receipt() {
    for (tool, arguments, said) in [
        (
            "memory.remember",
            json!({ "text": "Je préfère le thé" }),
            "Retenu : « Je préfère le thé »",
        ),
        (
            "memory.remember",
            json!({ "task": "fiche de révision", "text": "Un plan puis des exemples." }),
            "Procédure retenue pour « fiche de révision »",
        ),
        (
            "plugins.enable",
            json!({ "plugin": "jarvis.files" }),
            "Fonction activée",
        ),
        (
            "connections.add",
            json!({ "url": "https://mcp.example.com/mcp" }),
            "Connexion ajoutée : mcp.example.com",
        ),
        (
            "connections.link",
            json!({ "account": "gmail" }),
            "Compte lié : Gmail",
        ),
        (
            "settings.set",
            json!({ "key": "language", "value": "en" }),
            "Réglage en place, langue des réponses : anglais",
        ),
        (
            "settings.set",
            json!({ "key": "displayMode", "value": "borderless" }),
            "Réglage en place, mode d'affichage : plein écran fenêtré",
        ),
    ] {
        let mut asked = call(CORE_PLUGIN, tool);
        asked.arguments = arguments;
        let rules = core_policy(tool).expect(tool);
        assert_eq!(
            receipt(&asked, &rules, Done, None, Lang::Fr).as_deref(),
            Some(said)
        );
    }
}

#[test]
fn a_refused_connection_says_a_short_step_not_its_card() {
    let mut added = call(CORE_PLUGIN, "connections.add");
    added.arguments = json!({ "url": "https://mcp.example.com/mcp" });
    added.summary = Some("Ajouter la connexion mcp.example.com. Elle pourra lire.".to_owned());
    let rules = core_policy("connections.add").expect("a policy");
    assert_eq!(
        receipt(&added, &rules, Refused, None, Lang::Fr).as_deref(),
        Some("Ajouter la connexion mcp.example.com")
    );
}

#[test]
fn a_refused_plugin_is_said_by_its_name() {
    let rules = core_policy("plugins.enable").expect("a policy");
    let mut enable = call(CORE_PLUGIN, "plugins.enable");
    enable.arguments = json!({ "plugin": "jarvis.files" });
    let said = receipt(&enable, &rules, Refused, Some("Fichiers"), Lang::Fr).expect("a receipt");
    assert!(said.ends_with(" : « Fichiers »"), "{said}");
    assert!(!said.contains("jarvis.files"), "{said}");
}

#[test]
fn an_account_is_named_whether_it_was_linked_or_not() {
    let rules = core_policy("connections.link").expect("a policy");
    let mut link = call(CORE_PLUGIN, "connections.link");
    // The card's words, which are not the receipt's.
    link.summary = Some("Lier ton agenda Google".to_owned());
    link.arguments = json!({ "account": "google_calendar" });
    for (outcome, lang, said) in [
        (Done, Lang::Fr, "Compte lié : Google Agenda"),
        (Done, Lang::En, "Account linked: Google Calendar"),
        (Refused, Lang::Fr, "Lier Google Agenda"),
        (Failed, Lang::En, "Link Google Calendar"),
    ] {
        assert_eq!(
            receipt(&link, &rules, outcome, None, lang).as_deref(),
            Some(said)
        );
    }
}

#[test]
fn a_model_that_changes_after_the_answer_is_only_asked_for() {
    let mut asked = call(CORE_PLUGIN, "settings.set");
    asked.arguments = json!({ "key": "profile", "value": "qwen" });
    let rules = core_policy("settings.set").expect("a policy");
    let said = receipt(&asked, &rules, Done, None, Lang::Fr).expect("a receipt");
    assert!(said.starts_with("Réglage demandé, "), "{said}");
}

#[test]
fn a_step_that_failed_shows_a_file_by_its_name() {
    let mut rules = cancel();
    rules.ids = Vec::new();
    rules.paths = vec!["/path".to_owned()];
    rules.summary = Some(Localized::en_fr("Write {/path}", "Écrire {/path}"));
    let mut written = call("jarvis.files", "files.write");
    written.arguments = json!({ "path": "/home/me/Documents/notes.txt" });
    written.summary = Some("Écrire /home/me/Documents/notes.txt".to_owned());
    assert_eq!(
        receipt(&written, &rules, Failed, None, Lang::Fr).as_deref(),
        Some("Écrire notes.txt")
    );
}

#[test]
fn a_connection_never_shows_its_tools_name() {
    let said = |tool: &str, words: Option<&str>, to, outcome| {
        let rules = ToolRules {
            effect: ONLINE,
            receipt: words.map(|fr| Localized::en_fr("Done", fr)),
            label: None,
            ..cancel()
        };
        let mut online = call(&format!("{CONNECTION_OWNER_PREFIX}mail"), tool);
        online.summary = Some(format!("Utiliser « {tool} » en ligne"));
        online.arguments = json!({ "to": to });
        receipt(&online, &rules, outcome, None, Lang::Fr)
    };
    let paul = || json!(["paul@example.com"]);
    // A lookup Jarvis knows, whatever became of it.
    for outcome in [Done, Failed, Refused] {
        assert_eq!(said("search_threads", None, paul(), outcome), None);
    }
    for (tool, to, outcome, shown) in [
        ("create_draft", paul(), Done, "Brouillon créé"),
        ("create_draft", paul(), Failed, "Une action en ligne"),
        // An unknown server's `to` is not always a mail's.
        ("send_money", paul(), Done, "Brouillon créé"),
        ("send_money", paul(), Failed, "Une action en ligne"),
        ("delete_event", json!([]), Done, "Brouillon créé"),
        ("delete_event", json!([]), Refused, "Une action en ligne"),
    ] {
        assert_eq!(
            said(tool, Some("Brouillon créé"), to, outcome).as_deref(),
            Some(shown),
            "{tool} {outcome:?}"
        );
    }
}

#[test]
fn a_mail_sent_says_to_whom_with_its_copies() {
    let manifest = PluginManifest::from_toml(include_str!(
        "../../../../../plugins/mail/jarvis-plugin.toml"
    ))
    .unwrap();
    let send = manifest.engine.unwrap().tools;
    let send = send
        .into_iter()
        .find(|tool| tool.name == "mail.send")
        .unwrap();
    let rules = ToolRules::try_from(send).unwrap();
    let mut mail = call("jarvis.mail", "mail.send");
    mail.arguments = json!({
        "to": [{ "name": "Paul", "email": "paul@example.com" }],
        "cc": [{ "name": "Léa", "email": "lea@example.com" }],
        "subject": "Devis",
        "body": "Bonjour Paul.",
    });
    for (outcome, lang, said) in [
        (
            Done,
            Lang::Fr,
            "Mail envoyé à Paul <paul@example.com>, Léa <lea@example.com>",
        ),
        (
            Done,
            Lang::En,
            "Email sent to Paul <paul@example.com>, Léa <lea@example.com>",
        ),
        (
            Failed,
            Lang::Fr,
            "Envoyer un mail avec la fonction Mail à Paul <paul@example.com>, Léa <lea@example.com>",
        ),
        (
            Refused,
            Lang::En,
            "Send an email with Mail to Paul <paul@example.com>, Léa <lea@example.com>",
        ),
    ] {
        assert_eq!(
            receipt(&mail, &rules, outcome, None, lang).as_deref(),
            Some(said),
            "{outcome:?} {lang:?}"
        );
    }
}

#[test]
fn a_mail_of_a_known_server_says_to_whom_in_its_own_words() {
    let known = jarvis_protocol::mock::known_services();
    let gmail = known
        .service(&CatalogueId::new("gmail"))
        .expect("Gmail is known");
    let forward = gmail.tool("forward").expect("a known tool");
    let rules = ToolRules {
        effect: EACH_TIME,
        receipt: Some(Localized::en_fr("Email forwarded", "Mail transféré")),
        label: forward.label.clone(),
        card: forward.card.clone(),
        ..cancel()
    };
    let mut forward = call(&format!("{CONNECTION_OWNER_PREFIX}mail"), "forward");
    forward.arguments = json!({ "to": ["paul@example.com"], "bcc": ["lea@example.com"] });
    let said = |outcome| receipt(&forward, &rules, outcome, None, Lang::Fr);
    assert_eq!(
        said(Done).as_deref(),
        Some("Mail transféré à paul@example.com, lea@example.com")
    );
    assert_eq!(
        said(Failed).as_deref(),
        Some("Transférer un mail à paul@example.com, lea@example.com")
    );
}

#[test]
fn a_test_sending_tool_with_other_field_names_says_its_receipt() {
    let manifest = PluginManifest::from_toml(
        r#"
[plugin]
id = "jarvis.post"
name = "Post"
description = "Posts a message."
version = "0.1.0"
api = "1"
[engine]
mcp = [{ name = "post", bin = "jarvis-post" }]
[[engine.tools]]
name = "post.deliver"
effect = { changes = true, reversible = false, leaves = true, ask = "each-time" }
label = { en = "Post it", fr = "Poster" }
receipt = { en = "Posted", fr = "Posté" }
[[engine.tools.card]]
at = "/recipients"
kind = "people"
required = true
label = { en = "To", fr = "À" }
[[engine.tools.card]]
at = "/copy"
kind = "people"
label = { en = "Cc", fr = "Copie" }
[[engine.tools.card]]
at = "/message"
kind = "text"
"#,
    )
    .unwrap();
    let engine = manifest.engine.unwrap();
    let rules = ToolRules::try_from(engine.tools[0].clone()).unwrap();
    let mut deliver = call("jarvis.post", "post.deliver");
    deliver.arguments = json!({
        "recipients": ["paul@example.com"],
        "copy": ["lea@example.com"],
        "message": "Salut",
    });
    for (outcome, lang, said) in [
        (Done, Lang::Fr, "Posté à paul@example.com, lea@example.com"),
        (
            Failed,
            Lang::En,
            "Post it to paul@example.com, lea@example.com",
        ),
    ] {
        assert_eq!(
            receipt(&deliver, &rules, outcome, None, lang).as_deref(),
            Some(said),
            "{outcome:?} {lang:?}"
        );
    }
}

#[test]
fn a_local_connection_never_says_online_on_failure_or_refusal() {
    let rules = ToolRules {
        effect: ONLINE,
        receipt: Some(messages::localized(messages::local_action_done)),
        label: None,
        ..cancel()
    };
    let local = call(&format!("{CONNECTION_OWNER_PREFIX}local-1"), "read_note");
    assert_eq!(
        receipt(&local, &rules, Done, None, Lang::Fr).as_deref(),
        Some("Fait : Une action")
    );
    assert_eq!(
        receipt(&local, &rules, Done, None, Lang::En).as_deref(),
        Some("Done: An action")
    );
    for outcome in [Failed, Refused] {
        assert_eq!(
            receipt(&local, &rules, outcome, None, Lang::Fr).as_deref(),
            Some("Une action")
        );
        assert_eq!(
            receipt(&local, &rules, outcome, None, Lang::En).as_deref(),
            Some("An action")
        );
    }
}

#[test]
fn a_draft_is_never_said_as_sent() {
    let known = jarvis_protocol::mock::known_services();
    let draft = known
        .service(&CatalogueId::new("gmail"))
        .and_then(|server| server.tool("create_draft"))
        .expect("a known tool");
    let rules = ToolRules {
        effect: draft.effect,
        receipt: Some(Localized::en_fr("Draft created", "Brouillon créé")),
        label: draft.label.clone(),
        card: draft.card.clone(),
        ..cancel()
    };
    let mut create = call(&format!("{CONNECTION_OWNER_PREFIX}mail"), "create_draft");
    create.arguments = json!({ "to": ["paul@example.com"] });
    assert_eq!(
        receipt(&create, &rules, Done, None, Lang::Fr).as_deref(),
        Some("Brouillon créé")
    );
}
