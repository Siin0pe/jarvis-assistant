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

/// How the old manifest declared what the tool reads or changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OldAccess {
    Read,
    ReadShallow,
    Change,
}

#[derive(Clone, Copy, Debug)]
struct OldGuard {
    access: OldAccess,
    ask: OldAsk,
    leaves: bool,
    deletes: bool,
}

const fn old(access: OldAccess, ask: OldAsk, leaves: bool, deletes: bool) -> OldGuard {
    OldGuard {
        access,
        ask,
        leaves,
        deletes,
    }
}

/// Every delivered tool, as its manifest declared it before the neutral effect.
const PLUGIN_OLD: &[(&str, OldGuard)] = &[
    (
        "docx.edit",
        old(OldAccess::Change, OldAsk::Default, false, false),
    ),
    (
        "docx.edit_file",
        old(OldAccess::Change, OldAsk::Default, false, false),
    ),
    (
        "docx.read",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "docx.read_file",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "files.delete",
        old(OldAccess::Change, OldAsk::Default, false, true),
    ),
    (
        "files.drives",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "files.list",
        old(OldAccess::ReadShallow, OldAsk::Never, false, false),
    ),
    (
        "files.move",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "files.read",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "files.recent",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "files.rename",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "files.search",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "files.write",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "mail.list",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "mail.send",
        old(OldAccess::Change, OldAsk::EachTime, true, false),
    ),
    (
        "mail.thread",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "mail_templates.add",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "mail_templates.fill",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "mail_templates.list",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "mail_templates.remove",
        old(OldAccess::Change, OldAsk::Default, false, true),
    ),
    (
        "mail_templates.update",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "music.next",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "music.pause",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "music.play",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "music.playing",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "music.previous",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "notes.add",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "notes.list",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "notes.read",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "notes.remove",
        old(OldAccess::Change, OldAsk::Default, false, true),
    ),
    (
        "outlook_create_draft",
        old(OldAccess::Change, OldAsk::Default, true, false),
    ),
    (
        "outlook_create_event",
        old(OldAccess::Change, OldAsk::EachTime, true, false),
    ),
    (
        "outlook_get_event",
        old(OldAccess::Change, OldAsk::Default, true, false),
    ),
    (
        "outlook_get_message",
        old(OldAccess::Change, OldAsk::Default, true, false),
    ),
    (
        "outlook_list_events",
        old(OldAccess::Change, OldAsk::Default, true, false),
    ),
    (
        "outlook_search_messages",
        old(OldAccess::Change, OldAsk::Default, true, false),
    ),
    (
        "outlook_send_message",
        old(OldAccess::Change, OldAsk::EachTime, true, false),
    ),
    (
        "outlook_update_event",
        old(OldAccess::Change, OldAsk::EachTime, true, false),
    ),
    (
        "notes.update",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "office.list_open",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "pptx.edit",
        old(OldAccess::Change, OldAsk::Default, false, false),
    ),
    (
        "pptx.edit_file",
        old(OldAccess::Change, OldAsk::Default, false, false),
    ),
    (
        "pptx.read",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "pptx.read_file",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "reminders.cancel",
        old(OldAccess::Change, OldAsk::Default, false, true),
    ),
    (
        "reminders.create",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "reminders.done",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "reminders.list",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "reminders.snooze",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "reminders.update",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "screen.list",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "screen.look",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "study.add_card",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "study.cards_due",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "study.decks",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "study.quiz_answer",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "study.quiz_score",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "study.quiz_start",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "study.read_course",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "study.review_card",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "study.write_exercises",
        old(OldAccess::Change, OldAsk::Default, false, false),
    ),
    (
        "study.write_sheet",
        old(OldAccess::Change, OldAsk::Default, false, false),
    ),
    (
        "system.calculate",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "system.close_window",
        old(OldAccess::Change, OldAsk::Default, false, false),
    ),
    (
        "system.disks",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "system.duration",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "system.machine",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "system.minimize_all",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "system.open_app",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "system.open_folder",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "system.place_window",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "system.programs",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "system.set_volume",
        old(OldAccess::Change, OldAsk::Never, false, false),
    ),
    (
        "system.time",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "system.volume",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "system.when",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "websearch.query_api",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "websearch.read",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "websearch.search",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "writing.get_selection",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "writing.replace_selection",
        old(OldAccess::Change, OldAsk::Default, false, false),
    ),
    (
        "xlsx.read",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "xlsx.read_file",
        old(OldAccess::Read, OldAsk::Never, false, false),
    ),
    (
        "xlsx.write",
        old(OldAccess::Change, OldAsk::Default, false, false),
    ),
    (
        "xlsx.write_file",
        old(OldAccess::Change, OldAsk::Default, false, false),
    ),
    (
        "xlsx.write_formula",
        old(OldAccess::Change, OldAsk::EachTime, true, false),
    ),
    (
        "xlsx.write_formula_file",
        old(OldAccess::Change, OldAsk::EachTime, true, false),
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
    let read = old.access != OldAccess::Change;
    assert_eq!(effect.changes, !read, "{name}: changes");
    assert_eq!(effect.ask, ask, "{name}: ask");
    assert_eq!(
        shallow,
        old.access == OldAccess::ReadShallow,
        "{name}: shallow"
    );
    if !read {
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
        for tool in parsed.engine.into_iter().flat_map(|engine| engine.tools) {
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
                access: OldAccess::Change,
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
