//! The old and new guards of every delivered tool and every known service
//! tool (JAR-837): no tool may be less guarded after the neutral effect.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use jarvis_plugins::known_services;
use jarvis_protocol::{PluginManifest, ToolAsk, ToolEffect};

/// The old confirmation semantics of a tool, before the neutral effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OldAsk {
    Never,
    Default,
    EachTime,
}

#[derive(Clone, Copy, Debug)]
struct OldGuard {
    read: bool,
    shallow: bool,
    ask: OldAsk,
    leaves: bool,
    deletes: bool,
}

const fn old(read: bool, shallow: bool, ask: OldAsk, leaves: bool, deletes: bool) -> OldGuard {
    OldGuard {
        read,
        shallow,
        ask,
        leaves,
        deletes,
    }
}

/// Every delivered tool, as its manifest declared it before the neutral effect.
const PLUGIN_OLD: &[(&str, OldGuard)] = &[
    (
        "docx.edit",
        old(false, false, OldAsk::Default, false, false),
    ),
    (
        "docx.edit_file",
        old(false, false, OldAsk::Default, false, false),
    ),
    ("docx.read", old(true, false, OldAsk::Never, false, false)),
    (
        "docx.read_file",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "files.delete",
        old(false, false, OldAsk::Default, false, true),
    ),
    (
        "files.drives",
        old(true, false, OldAsk::Never, false, false),
    ),
    ("files.list", old(true, true, OldAsk::Never, false, false)),
    ("files.move", old(false, false, OldAsk::Never, false, false)),
    ("files.read", old(true, false, OldAsk::Never, false, false)),
    (
        "files.recent",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "files.rename",
        old(false, false, OldAsk::Never, false, false),
    ),
    (
        "files.search",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "files.write",
        old(false, false, OldAsk::Never, false, false),
    ),
    ("mail.list", old(true, false, OldAsk::Never, false, false)),
    (
        "mail.send",
        old(false, false, OldAsk::EachTime, true, false),
    ),
    ("mail.thread", old(true, false, OldAsk::Never, false, false)),
    (
        "mail_templates.add",
        old(false, false, OldAsk::Never, false, false),
    ),
    (
        "mail_templates.fill",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "mail_templates.list",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "mail_templates.remove",
        old(false, false, OldAsk::Default, false, true),
    ),
    (
        "mail_templates.update",
        old(false, false, OldAsk::Never, false, false),
    ),
    ("music.next", old(false, false, OldAsk::Never, false, false)),
    (
        "music.pause",
        old(false, false, OldAsk::Never, false, false),
    ),
    ("music.play", old(false, false, OldAsk::Never, false, false)),
    (
        "music.playing",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "music.previous",
        old(false, false, OldAsk::Never, false, false),
    ),
    ("notes.add", old(false, false, OldAsk::Never, false, false)),
    ("notes.list", old(true, false, OldAsk::Never, false, false)),
    ("notes.read", old(true, false, OldAsk::Never, false, false)),
    (
        "notes.remove",
        old(false, false, OldAsk::Default, false, true),
    ),
    (
        "notes.update",
        old(false, false, OldAsk::Never, false, false),
    ),
    (
        "office.list_open",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "pptx.edit",
        old(false, false, OldAsk::Default, false, false),
    ),
    (
        "pptx.edit_file",
        old(false, false, OldAsk::Default, false, false),
    ),
    ("pptx.read", old(true, false, OldAsk::Never, false, false)),
    (
        "pptx.read_file",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "reminders.cancel",
        old(false, false, OldAsk::Default, false, true),
    ),
    (
        "reminders.create",
        old(false, false, OldAsk::Never, false, false),
    ),
    (
        "reminders.done",
        old(false, false, OldAsk::Never, false, false),
    ),
    (
        "reminders.list",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "reminders.snooze",
        old(false, false, OldAsk::Never, false, false),
    ),
    (
        "reminders.update",
        old(false, false, OldAsk::Never, false, false),
    ),
    ("screen.list", old(true, false, OldAsk::Never, false, false)),
    ("screen.look", old(true, false, OldAsk::Never, false, false)),
    (
        "study.add_card",
        old(false, false, OldAsk::Never, false, false),
    ),
    (
        "study.cards_due",
        old(true, false, OldAsk::Never, false, false),
    ),
    ("study.decks", old(true, false, OldAsk::Never, false, false)),
    (
        "study.quiz_answer",
        old(false, false, OldAsk::Never, false, false),
    ),
    (
        "study.quiz_score",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "study.quiz_start",
        old(false, false, OldAsk::Never, false, false),
    ),
    (
        "study.read_course",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "study.review_card",
        old(false, false, OldAsk::Never, false, false),
    ),
    (
        "study.write_exercises",
        old(false, false, OldAsk::Default, false, false),
    ),
    (
        "study.write_sheet",
        old(false, false, OldAsk::Default, false, false),
    ),
    (
        "system.calculate",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "system.close_window",
        old(false, false, OldAsk::Default, false, false),
    ),
    (
        "system.disks",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "system.duration",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "system.machine",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "system.minimize_all",
        old(false, false, OldAsk::Never, false, false),
    ),
    (
        "system.open_app",
        old(false, false, OldAsk::Never, false, false),
    ),
    (
        "system.open_folder",
        old(false, false, OldAsk::Never, false, false),
    ),
    (
        "system.place_window",
        old(false, false, OldAsk::Never, false, false),
    ),
    (
        "system.programs",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "system.set_volume",
        old(false, false, OldAsk::Never, false, false),
    ),
    ("system.time", old(true, false, OldAsk::Never, false, false)),
    (
        "system.volume",
        old(true, false, OldAsk::Never, false, false),
    ),
    ("system.when", old(true, false, OldAsk::Never, false, false)),
    (
        "websearch.query_api",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "websearch.read",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "websearch.search",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "writing.get_selection",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "writing.replace_selection",
        old(false, false, OldAsk::Default, false, false),
    ),
    ("xlsx.read", old(true, false, OldAsk::Never, false, false)),
    (
        "xlsx.read_file",
        old(true, false, OldAsk::Never, false, false),
    ),
    (
        "xlsx.write",
        old(false, false, OldAsk::Default, false, false),
    ),
    (
        "xlsx.write_file",
        old(false, false, OldAsk::Default, false, false),
    ),
    (
        "xlsx.write_formula",
        old(false, false, OldAsk::EachTime, true, false),
    ),
    (
        "xlsx.write_formula_file",
        old(false, false, OldAsk::EachTime, true, false),
    ),
];

/// Every tool of a known service, as the connection policy judged it before
/// the neutral effect.
const KNOWN_OLD: &[(&str, &str, OldAsk)] = &[
    ("gmail", "create_draft", OldAsk::Default),
    ("gmail", "create_filter", OldAsk::EachTime),
    ("gmail", "create_label", OldAsk::Default),
    ("gmail", "forward", OldAsk::EachTime),
    ("gmail", "get_draft", OldAsk::Default),
    ("gmail", "get_message", OldAsk::Default),
    ("gmail", "get_thread", OldAsk::Default),
    ("gmail", "label_message", OldAsk::Default),
    ("gmail", "label_thread", OldAsk::Default),
    ("gmail", "list_drafts", OldAsk::Default),
    ("gmail", "list_filters", OldAsk::Default),
    ("gmail", "list_labels", OldAsk::Default),
    ("gmail", "mark_message_spam", OldAsk::Default),
    ("gmail", "mark_thread_spam", OldAsk::Default),
    ("gmail", "reply", OldAsk::EachTime),
    ("gmail", "search_threads", OldAsk::Default),
    ("gmail", "send_message", OldAsk::EachTime),
    ("gmail", "trash_message", OldAsk::EachTime),
    ("gmail", "trash_thread", OldAsk::EachTime),
    ("gmail", "unlabel_message", OldAsk::Default),
    ("gmail", "unlabel_thread", OldAsk::Default),
    ("gmail", "unmark_message_spam", OldAsk::Default),
    ("gmail", "unmark_thread_spam", OldAsk::Default),
    ("gmail", "untrash_message", OldAsk::EachTime),
    ("gmail", "untrash_thread", OldAsk::EachTime),
    ("gmail", "update_draft", OldAsk::Default),
    ("gmail", "update_label", OldAsk::Default),
    ("gmail", "update_message_labels", OldAsk::Default),
    ("google_calendar", "create_event", OldAsk::Default),
    ("google_calendar", "delete_event", OldAsk::EachTime),
    ("google_calendar", "get_event", OldAsk::Default),
    ("google_calendar", "list_calendars", OldAsk::Default),
    ("google_calendar", "list_events", OldAsk::Default),
    ("google_calendar", "respond_to_event", OldAsk::Default),
    ("google_calendar", "search_events", OldAsk::Default),
    ("google_calendar", "suggest_time", OldAsk::Default),
    ("google_calendar", "update_event", OldAsk::Default),
    ("google_docs", "append_to_doc", OldAsk::Default),
    ("google_docs", "read_doc", OldAsk::Default),
    ("google_docs", "replace_in_doc", OldAsk::EachTime),
    ("google_drive", "copy_file", OldAsk::Default),
    ("google_drive", "create_file", OldAsk::Default),
    ("google_drive", "get_file_metadata", OldAsk::Default),
    ("google_drive", "list_recent_files", OldAsk::Default),
    ("google_drive", "read_file_content", OldAsk::Default),
    ("google_drive", "search_files", OldAsk::Default),
    ("google_drive", "share_file", OldAsk::EachTime),
    ("google_drive", "trash_file", OldAsk::EachTime),
    ("google_drive", "update_file", OldAsk::Default),
    ("google_sheets", "append_values", OldAsk::Default),
    ("google_sheets", "batch_clear_values", OldAsk::EachTime),
    ("google_sheets", "get_spreadsheet", OldAsk::Default),
    ("google_sheets", "get_values", OldAsk::Default),
    ("google_sheets", "update_formulas", OldAsk::EachTime),
    ("google_sheets", "update_values", OldAsk::Default),
    ("google_slides", "add_slide", OldAsk::Default),
    ("google_slides", "read_presentation", OldAsk::Default),
    ("google_slides", "read_slide_page", OldAsk::Default),
    ("google_slides", "replace_in_slides", OldAsk::EachTime),
    ("outlook", "outlook_create_draft", OldAsk::Default),
    ("outlook", "outlook_get_message", OldAsk::Default),
    ("outlook", "outlook_search_messages", OldAsk::Default),
    ("outlook", "outlook_send_message", OldAsk::EachTime),
    ("outlook_calendar", "outlook_create_event", OldAsk::EachTime),
    ("outlook_calendar", "outlook_get_event", OldAsk::Default),
    ("outlook_calendar", "outlook_list_events", OldAsk::Default),
    ("outlook_calendar", "outlook_update_event", OldAsk::EachTime),
];

fn old_plugin(name: &str) -> OldGuard {
    PLUGIN_OLD
        .iter()
        .find(|(tool, _)| *tool == name)
        .unwrap_or_else(|| panic!("no old guard for delivered tool {name}"))
        .1
}

fn old_known(service: &str, tool: &str) -> OldAsk {
    KNOWN_OLD
        .iter()
        .find(|(id, name, _)| *id == service && *name == tool)
        .unwrap_or_else(|| panic!("no old guard for known service {service} tool {tool}"))
        .2
}

/// The new effect is never less guarded than the old declaration.
fn not_less_guarded(old: OldGuard, effect: ToolEffect, shallow: bool, name: &str) {
    let ask = match old.ask {
        OldAsk::Never => ToolAsk::Never,
        OldAsk::Default => ToolAsk::Default,
        OldAsk::EachTime => ToolAsk::EachTime,
    };
    assert_eq!(effect.changes, !old.read, "{name}: changes");
    assert_eq!(effect.ask, ask, "{name}: ask");
    assert_eq!(shallow, old.shallow && old.read, "{name}: shallow");
    if !old.read {
        assert!(!shallow, "{name}: a change is never shallow");
    }
    if old.ask != OldAsk::Never {
        assert_eq!(effect.leaves, old.leaves, "{name}: leaves");
    }
    assert_eq!(effect.deletes(), old.deletes, "{name}: deletes");
}

#[test]
fn every_delivered_tool_is_covered_by_the_table() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
    let mut seen = BTreeSet::new();
    for folder in fs::read_dir(&root).expect("the plugins folder") {
        let folder = folder.expect("a plugin folder").path();
        let manifest = folder.join("jarvis-plugin.toml");
        if !manifest.is_file() || folder.ends_with("echo") {
            continue;
        }
        let text = fs::read_to_string(&manifest).expect("a manifest");
        let parsed = PluginManifest::from_toml(&text)
            .unwrap_or_else(|err| panic!("{}: {err}", manifest.display()));
        for tool in parsed.engine.map(|engine| engine.tools).unwrap_or_default() {
            let old = old_plugin(&tool.name);
            not_less_guarded(old, tool.effect, tool.shallow, &tool.name);
            seen.insert(tool.name);
        }
    }
    let listed: BTreeSet<String> = PLUGIN_OLD
        .iter()
        .map(|(name, _)| (*name).to_owned())
        .collect();
    assert_eq!(
        seen, listed,
        "the old/new table matches the delivered tools"
    );
}

#[test]
fn every_known_service_tool_is_covered_by_the_table() {
    let known = known_services();
    let mut seen = BTreeSet::new();
    for server in &known.servers {
        let id = server.entry.id.as_str();
        for tool in &server.tools {
            let old_ask = old_known(id, &tool.name);
            let old = OldGuard {
                read: false,
                shallow: false,
                ask: old_ask,
                leaves: true,
                deletes: false,
            };
            not_less_guarded(old, tool.effect, false, &format!("{id}.{}", tool.name));
            seen.insert((id.to_owned(), tool.name.clone()));
        }
    }
    let listed: BTreeSet<(String, String)> = KNOWN_OLD
        .iter()
        .map(|(id, name, _)| ((*id).to_owned(), (*name).to_owned()))
        .collect();
    assert_eq!(seen, listed, "the old/new table matches the known services");
}
