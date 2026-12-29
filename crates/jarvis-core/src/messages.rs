//! What the core shows and says, read from its Fluent catalogues
//! (`texts/<lang>.ftl`, ADR-0175): one function per message, its arguments
//! the message's variables.
//!
//! The caller chooses the language: the turn's for what answers a request,
//! the setting's for the rest (ADR-0082). What only the model reads stays in
//! the code, as do the rules that understand a request or read it aloud.

use std::sync::LazyLock;

use jarvis_protocol::i18n::{Catalogues, MessageArgs};
use jarvis_protocol::{Lang, Localized, ToolLabel};

/// The catalogue of `lang`, built into the binary.
const fn source(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => include_str!("../texts/fr.ftl"),
        Lang::En => include_str!("../texts/en.ftl"),
    }
}

/// `None` when a catalogue cannot be read, which the tests refuse.
static CATALOGUES: LazyLock<Option<Catalogues>> = LazyLock::new(|| {
    Catalogues::parse(Lang::ALL.map(|lang| (lang, source(lang))))
        .inspect_err(|error| tracing::error!(%error, "cannot read the core's catalogues"))
        .ok()
});

/// The message `id` in `lang`; its id when the catalogues cannot give it,
/// which the tests refuse.
fn say(lang: Lang, id: &'static str, args: &MessageArgs<'_>) -> String {
    let Some(catalogues) = CATALOGUES.as_ref() else {
        return id.to_owned();
    };
    catalogues.format(lang, id, args).unwrap_or_else(|error| {
        tracing::error!(%error, id, "cannot format a message of the core");
        id.to_owned()
    })
}

/// A value a message's variable takes.
trait Variable<'a> {
    fn put(self, args: MessageArgs<'a>, name: &'a str) -> MessageArgs<'a>;
}

impl<'a> Variable<'a> for &'a str {
    fn put(self, args: MessageArgs<'a>, name: &'a str) -> MessageArgs<'a> {
        args.text(name, self)
    }
}

impl<'a> Variable<'a> for i64 {
    fn put(self, args: MessageArgs<'a>, name: &'a str) -> MessageArgs<'a> {
        args.number(name, self)
    }
}

impl<'a> Variable<'a> for f64 {
    fn put(self, args: MessageArgs<'a>, name: &'a str) -> MessageArgs<'a> {
        args.decimal(name, self)
    }
}

/// Declares one function per message of the catalogues, and for the tests the
/// list of them with their variables.
macro_rules! messages {
    ($($name:ident($($arg:ident: $kind:ty),*) => $id:literal;)*) => {
        $(
            pub(crate) fn $name(lang: Lang $(, $arg: $kind)*) -> String {
                let args = MessageArgs::new();
                $(let args = $arg.put(args, stringify!($arg));)*
                say(lang, $id, &args)
            }
        )*

        #[cfg(test)]
        const DECLARED: &[(&str, &[(&str, &str)])] =
            &[$(($id, &[$((stringify!($arg), stringify!($kind))),*])),*];
    };
}

messages! {
    paused() => "paused";
    here() => "here";
    goodbye() => "goodbye";
    nothing_said() => "nothing-said";
    still_answering() => "still-answering";
    confirm_on_screen() => "confirm-on-screen";
    no_card_open() => "no-card-open";
    unclear_answer() => "unclear-answer";
    new_conversation() => "new-conversation";
    voice_off() => "voice-off";
    voice_on() => "voice-on";
    relaunching() => "relaunching";
    model_not_ready() => "model-not-ready";
    too_many_files() => "too-many-files";
    too_many_images() => "too-many-images";
    images_unseen(names: &str) => "images-unseen";
    images_not_opened(names: &str) => "images-not-opened";
    long_file_reading() => "long-file-reading";
    long_file_partly_read(name: &str) => "long-file-partly-read";
    update_installing() => "update-installing";
    voice_cannot_speak() => "voice-cannot-speak";
    voices_unreadable() => "voices-unreadable";
    theme_not_recorded() => "theme-not-recorded";
    model_down() => "model-down";
    working_on_it() => "working-on-it";
    part_not_read() => "part-not-read";
    voice_on_not_recorded() => "voice-on-not-recorded";
    voice_off_not_recorded() => "voice-off-not-recorded";
    push_to_talk_on() => "push-to-talk-on";
    microphone_off() => "microphone-off";
    voice_settings_refused() => "voice-settings-refused";
    settings_not_recorded() => "settings-not-recorded";
    model_switch_refused() => "model-switch-refused";
    permissions_not_saved() => "permissions-not-saved";
    memory_refusal_empty() => "memory-refusal-empty";
    memory_refusal_preference_too_long(max: i64) => "memory-refusal-preference-too-long";
    memory_refusal_procedure_too_long(max: i64) => "memory-refusal-procedure-too-long";
    memory_refusal_too_long() => "memory-refusal-too-long";
    preference_noted(text: &str) => "preference-noted";
    procedure_noted(task: &str) => "procedure-noted";
    tool_quoted(label: &str) => "tool-quoted";
    setting_changed_notice(name: &str, from: &str, before: &str, after: &str) => "setting-changed-notice";
    setting_from(value: &str, vowel: &str) => "setting-from";
    answer_cut_too_long() => "answer-cut-too-long";
    request_too_long() => "request-too-long";
    not_done_yet() => "not-done-yet";
    declined() => "declined";
    mail_correction_draft() => "mail-correction-draft";
    mail_correction_not_sent() => "mail-correction-not-sent";
    mail_correction_not_written() => "mail-correction-not-written";
    mail_link_hint() => "mail-link-hint";
    answer_not_counted() => "answer-not-counted";
    question_still(question: &str) => "question-still";
    profile_stayed(next: &str, previous: &str) => "profile-stayed";
    profile_neither(next: &str, previous: &str) => "profile-neither";
    profile_not_recorded(next: &str) => "profile-not-recorded";
    profile_switch_failed() => "profile-switch-failed";
    profile_restart_failed(profile: &str) => "profile-restart-failed";
    profile_smaller_context(profile: &str, asked: &str) => "profile-smaller-context";
    profile_start_failed(profile: &str) => "profile-start-failed";
    plugin_given_up(name: &str) => "plugin-given-up";
    plugin_given_up_again(name: &str) => "plugin-given-up-again";
    plugin_not_recorded(name: &str) => "plugin-not-recorded";
    plugins_also_disabled(names: &str) => "plugins-also-disabled";
    list_and(rest: &str, last: &str) => "list-and";
    tool_ui_show() => "tool-ui-show";
    tool_listen_pause() => "tool-listen-pause";
    tool_turn_stop() => "tool-turn-stop";
    tool_load_skill() => "tool-load-skill";
    tool_settings_get() => "tool-settings-get";
    tool_settings_set() => "tool-settings-set";
    tool_memory_remember() => "tool-memory-remember";
    tool_plugins_list() => "tool-plugins-list";
    tool_plugins_enable() => "tool-plugins-enable";
    tool_connections_find() => "tool-connections-find";
    tool_connections_add() => "tool-connections-add";
    tool_connections_link() => "tool-connections-link";
    tool_tools_load() => "tool-tools-load";
    remembered_receipt(text: &str) => "remembered-receipt";
    remember_step(text: &str) => "remember-step";
    procedure_remembered_receipt(task: &str) => "procedure-remembered-receipt";
    remember_procedure_step(task: &str) => "remember-procedure-step";
    plugin_turned_on() => "plugin-turned-on";
    turn_on_plugin(plugin: &str) => "turn-on-plugin";
    turn_on_named_plugin(name: &str) => "turn-on-named-plugin";
    account_linked(name: &str) => "account-linked";
    account_link(name: &str) => "account-link";
    account_google_calendar() => "account-google-calendar";
    account_outlook_calendar() => "account-outlook-calendar";
    account_awaited(name: &str) => "account-awaited";
    connection_card(host: &str) => "connection-card";
    connection_added(host: &str) => "connection-added";
    connection_add(host: &str) => "connection-add";
    link_gmail_title() => "link-gmail-title";
    link_gmail_gives() => "link-gmail-gives";
    link_outlook_title() => "link-outlook-title";
    link_outlook_gives() => "link-outlook-gives";
    link_outlook_calendar_title() => "link-outlook-calendar-title";
    link_outlook_calendar_gives() => "link-outlook-calendar-gives";
    link_calendar_title() => "link-calendar-title";
    link_calendar_gives() => "link-calendar-gives";
    link_drive_title() => "link-drive-title";
    link_drive_gives() => "link-drive-gives";
    link_sheets_title() => "link-sheets-title";
    link_sheets_gives() => "link-sheets-gives";
    link_docs_title() => "link-docs-title";
    link_docs_gives() => "link-docs-gives";
    link_slides_title() => "link-slides-title";
    link_slides_gives() => "link-slides-gives";
    name_after(name: &str) => "name-after";
    plan_start(steps: &str) => "plan-start";
    plan_ask() => "plan-ask";
    use_a_tool() => "use-a-tool";
    said_holds_one(said: &str, folder: &str) => "said-holds-one";
    said_holds_several(said: &str, folders: &str) => "said-holds-several";
    summary_holds_one(summary: &str, folder: &str) => "summary-holds-one";
    summary_holds_several(summary: &str, folders: &str) => "summary-holds-several";
    with_content(step: &str) => "with-content";
    lost_without_bin() => "lost-without-bin";
    delete_folder() => "delete-folder";
    folder_deletion_switch() => "folder-deletion-switch";
    receipt_sent(done: &str, to: &str) => "receipt-sent";
    receipt_done(step: &str) => "receipt-done";
    action_online() => "action-online";
    action_unknown() => "action-unknown";
    local_action_done() => "local-action-done";
    online_action_done() => "online-action-done";
    use_tool_online(tool: &str) => "use-tool-online";
    mail_send(to: &str) => "mail-send";
    mail_forward(to: &str) => "mail-forward";
    field_line(label: &str, value: &str) => "field-line";
    field_to() => "field-to";
    field_cc() => "field-cc";
    field_bcc() => "field-bcc";
    field_subject() => "field-subject";
    field_reply() => "field-reply";
    replacement(find: &str, replace: &str) => "replacement";
    replacement_empty(find: &str) => "replacement-empty";
    doc_append(name: &str) => "doc-append";
    doc_replace(name: &str) => "doc-replace";
    slide_replace(name: &str) => "slide-replace";
    slide_add(name: &str) => "slide-add";
    slide_added_text(title: &str, text: &str) => "slide-added-text";
    role_view() => "role-view";
    role_comment() => "role-comment";
    role_edit() => "role-edit";
    file_create() => "file-create";
    file_create_named(title: &str) => "file-create-named";
    file_type(mime: &str) => "file-type";
    file_copy_as(file: &str, title: &str) => "file-copy-as";
    file_copy(file: &str) => "file-copy";
    file_rename(file: &str, title: &str) => "file-rename";
    file_update(file: &str) => "file-update";
    file_new_name(title: &str) => "file-new-name";
    file_description_cleared() => "file-description-cleared";
    file_description(description: &str) => "file-description";
    file_starred() => "file-starred";
    file_unstarred() => "file-unstarred";
    file_share(file: &str, email: &str, role: &str) => "file-share";
    file_share_detail(file: &str, email: &str, role: &str) => "file-share-detail";
    file_trash(file: &str) => "file-trash";
    cells_clear(name: &str, ranges: &str, count: i64) => "cells-clear";
    rows_append(name: &str, range: &str, count: i64) => "rows-append";
    cells_write(name: &str, range: &str) => "cells-write";
    formulas_write(name: &str, range: &str, count: i64) => "formulas-write";
    cell_unchanged() => "cell-unchanged";
    cell_empty() => "cell-empty";
    step_set_setting(name: &str, value: &str) => "step-set-setting";
    value_on() => "value-on";
    value_off() => "value-off";
    value_none() => "value-none";
    value_default() => "value-default";
    value_dark() => "value-dark";
    value_light_theme() => "value-light-theme";
    value_language(code: &str) => "value-language";
    value_beta() => "value-beta";
    value_stable() => "value-stable";
    value_left() => "value-left";
    value_top() => "value-top";
    value_right() => "value-right";
    value_full_screen() => "value-full-screen";
    value_borderless() => "value-borderless";
    value_windowed() => "value-windowed";
    value_medium() => "value-medium";
    value_heavy() => "value-heavy";
    value_fast() => "value-fast";
    value_precise() => "value-precise";
    value_automatic() => "value-automatic";
    value_processor() => "value-processor";
    value_light_model() => "value-light-model";
    value_standard() => "value-standard";
    question_with_before(name: &str, after: &str, before: &str) => "question-with-before";
    question_setting(name: &str, after: &str) => "question-setting";
    setting_in_place(name: &str, after: &str) => "setting-in-place";
    setting_asked(name: &str, after: &str) => "setting-asked";
    decimal_number(whole: &str, fraction: &str) => "decimal-number";
    seconds_said(number: &str, seconds: f64) => "seconds-said";
    key_shift() => "key-shift";
    key_space() => "key-space";
    key_enter() => "key-enter";
    key_escape() => "key-escape";
    key_delete() => "key-delete";
    key_numpad(digit: &str) => "key-numpad";
    hours_range(start: &str, end: &str) => "hours-range";
    setting_language() => "setting-language";
    setting_voice_output() => "setting-voice-output";
    setting_voice_fr() => "setting-voice-fr";
    setting_voice_en() => "setting-voice-en";
    setting_theme() => "setting-theme";
    setting_profile() => "setting-profile";
    setting_thinking() => "setting-thinking";
    setting_input_device() => "setting-input-device";
    setting_echo_cancellation() => "setting-echo-cancellation";
    setting_recognition_model() => "setting-recognition-model";
    setting_screen_reading() => "setting-screen-reading";
    setting_context_size() => "setting-context-size";
    setting_graphics() => "setting-graphics";
    setting_wake_word() => "setting-wake-word";
    setting_push_to_talk() => "setting-push-to-talk";
    setting_idle_timeout_ms() => "setting-idle-timeout-ms";
    setting_follow_up_ms() => "setting-follow-up-ms";
    setting_auto_pause_ms() => "setting-auto-pause-ms";
    setting_quiet_hours() => "setting-quiet-hours";
    setting_reduced_motion() => "setting-reduced-motion";
    setting_show_telemetry() => "setting-show-telemetry";
    setting_function_bar() => "setting-function-bar";
    setting_display_mode() => "setting-display-mode";
    setting_minimal_view() => "setting-minimal-view";
    setting_shortcut_wake() => "setting-shortcut-wake";
    setting_shortcut_pause() => "setting-shortcut-pause";
    setting_shortcut_stop() => "setting-shortcut-stop";
    setting_memory() => "setting-memory";
    setting_auto_update_check() => "setting-auto-update-check";
    setting_update_channel() => "setting-update-channel";
    calendar_create_event_step() => "calendar-create-event-step";
    calendar_create_event_done() => "calendar-create-event-done";
    calendar_update_event_step() => "calendar-update-event-step";
    calendar_update_event_done() => "calendar-update-event-done";
    calendar_delete_event_step() => "calendar-delete-event-step";
    calendar_delete_event_done() => "calendar-delete-event-done";
    calendar_respond_to_event_step() => "calendar-respond-to-event-step";
    calendar_respond_to_event_done() => "calendar-respond-to-event-done";
    gmail_create_draft_step() => "gmail-create-draft-step";
    gmail_create_draft_done() => "gmail-create-draft-done";
    outlook_create_draft_step() => "outlook-create-draft-step";
    outlook_create_draft_done() => "outlook-create-draft-done";
    outlook_send_message_step() => "outlook-send-message-step";
    outlook_send_message_done() => "outlook-send-message-done";
    gmail_update_draft_step() => "gmail-update-draft-step";
    gmail_update_draft_done() => "gmail-update-draft-done";
    gmail_send_message_step() => "gmail-send-message-step";
    gmail_send_message_done() => "gmail-send-message-done";
    gmail_reply_step() => "gmail-reply-step";
    gmail_reply_done() => "gmail-reply-done";
    gmail_forward_step() => "gmail-forward-step";
    gmail_forward_done() => "gmail-forward-done";
    gmail_create_label_step() => "gmail-create-label-step";
    gmail_create_label_done() => "gmail-create-label-done";
    gmail_update_label_step() => "gmail-update-label-step";
    gmail_update_label_done() => "gmail-update-label-done";
    gmail_create_filter_step() => "gmail-create-filter-step";
    gmail_create_filter_done() => "gmail-create-filter-done";
    gmail_update_message_labels_step() => "gmail-update-message-labels-step";
    gmail_update_message_labels_done() => "gmail-update-message-labels-done";
    gmail_label_message_step() => "gmail-label-message-step";
    gmail_label_message_done() => "gmail-label-message-done";
    gmail_label_thread_step() => "gmail-label-thread-step";
    gmail_label_thread_done() => "gmail-label-thread-done";
    gmail_unlabel_message_step() => "gmail-unlabel-message-step";
    gmail_unlabel_message_done() => "gmail-unlabel-message-done";
    gmail_unlabel_thread_step() => "gmail-unlabel-thread-step";
    gmail_unlabel_thread_done() => "gmail-unlabel-thread-done";
    gmail_mark_message_spam_step() => "gmail-mark-message-spam-step";
    gmail_mark_message_spam_done() => "gmail-mark-message-spam-done";
    gmail_mark_thread_spam_step() => "gmail-mark-thread-spam-step";
    gmail_mark_thread_spam_done() => "gmail-mark-thread-spam-done";
    gmail_unmark_message_spam_step() => "gmail-unmark-message-spam-step";
    gmail_unmark_message_spam_done() => "gmail-unmark-message-spam-done";
    gmail_unmark_thread_spam_step() => "gmail-unmark-thread-spam-step";
    gmail_unmark_thread_spam_done() => "gmail-unmark-thread-spam-done";
    gmail_trash_message_step() => "gmail-trash-message-step";
    gmail_trash_message_done() => "gmail-trash-message-done";
    gmail_trash_thread_step() => "gmail-trash-thread-step";
    gmail_trash_thread_done() => "gmail-trash-thread-done";
    gmail_untrash_message_step() => "gmail-untrash-message-step";
    gmail_untrash_message_done() => "gmail-untrash-message-done";
    gmail_untrash_thread_step() => "gmail-untrash-thread-step";
    gmail_untrash_thread_done() => "gmail-untrash-thread-done";
    drive_create_file_step() => "drive-create-file-step";
    drive_create_file_done() => "drive-create-file-done";
    drive_copy_file_step() => "drive-copy-file-step";
    drive_copy_file_done() => "drive-copy-file-done";
    drive_update_file_step() => "drive-update-file-step";
    drive_update_file_done() => "drive-update-file-done";
    drive_share_file_step() => "drive-share-file-step";
    drive_share_file_done() => "drive-share-file-done";
    drive_trash_file_step() => "drive-trash-file-step";
    drive_trash_file_done() => "drive-trash-file-done";
    sheets_append_values_step() => "sheets-append-values-step";
    sheets_append_values_done() => "sheets-append-values-done";
    sheets_update_values_step() => "sheets-update-values-step";
    sheets_update_values_done() => "sheets-update-values-done";
    sheets_update_formulas_step() => "sheets-update-formulas-step";
    sheets_update_formulas_done() => "sheets-update-formulas-done";
    sheets_batch_clear_values_step() => "sheets-batch-clear-values-step";
    sheets_batch_clear_values_done() => "sheets-batch-clear-values-done";
    docs_append_to_doc_step() => "docs-append-to-doc-step";
    docs_append_to_doc_done() => "docs-append-to-doc-done";
    docs_replace_in_doc_step() => "docs-replace-in-doc-step";
    docs_replace_in_doc_done() => "docs-replace-in-doc-done";
    slides_add_slide_step() => "slides-add-slide-step";
    slides_add_slide_done() => "slides-add-slide-done";
    slides_replace_in_slides_step() => "slides-replace-in-slides-step";
    slides_replace_in_slides_done() => "slides-replace-in-slides-done";
}

/// A tool's label in every language.
pub(crate) fn label(words: impl Fn(Lang) -> String) -> ToolLabel {
    Lang::ALL
        .into_iter()
        .filter(|&lang| lang != Lang::En)
        .fold(ToolLabel::new(words(Lang::En)), |label, lang| {
            label.with(lang, words(lang))
        })
}

/// A summary or a receipt in every language.
pub(crate) fn localized(words: impl Fn(Lang) -> String) -> Localized {
    Lang::ALL
        .into_iter()
        .filter(|&lang| lang != Lang::En)
        .fold(Localized::new(words(Lang::En)), |text, lang| {
            text.with(lang, words(lang))
        })
}

/// `items` as a list in a sentence: « a, b et c ».
pub(crate) fn joined(lang: Lang, items: &[impl AsRef<str>]) -> String {
    let Some((last, rest)) = items.split_last() else {
        return String::new();
    };
    if rest.is_empty() {
        return last.as_ref().to_owned();
    }
    let rest: Vec<&str> = rest.iter().map(AsRef::as_ref).collect();
    list_and(lang, &rest.join(", "), last.as_ref())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// Formatted from its own catalogue alone, so English cannot stand in for
    /// a message another language lacks.
    #[test]
    fn every_message_is_formatted_in_every_language() {
        for lang in Lang::ALL {
            let alone = Catalogues::parse([(Lang::En, source(lang))]).expect("a valid catalogue");
            for (id, variables) in DECLARED {
                let args = variables
                    .iter()
                    .fold(MessageArgs::new(), |args, &(name, kind)| match kind {
                        "i64" => args.number(name, 2),
                        "f64" => args.decimal(name, 1.5),
                        _ => args.text(name, "x"),
                    });
                let said = alone.format(Lang::En, id, &args);
                assert!(said.is_ok(), "{lang:?} {id}: {said:?}");
            }
        }
    }

    #[test]
    fn no_message_of_a_catalogue_is_left_unused() {
        let declared: BTreeSet<&str> = DECLARED.iter().map(|&(id, _)| id).collect();
        for lang in Lang::ALL {
            let written: BTreeSet<&str> = source(lang)
                .lines()
                .filter(|line| line.starts_with(|first: char| first.is_ascii_lowercase()))
                .filter_map(|line| line.split_once(" =").map(|(id, _)| id))
                .collect();
            assert_eq!(written, declared, "{lang:?}");
        }
    }

    #[test]
    fn a_count_picks_the_words_of_each_language() {
        for (lang, count, said) in [
            (Lang::Fr, 1, "Ajouter une ligne à « Bilan » (plage A1)"),
            (Lang::Fr, 0, "Ajouter 0 lignes à « Bilan » (plage A1)"),
            (Lang::En, 3, "Add 3 rows to “Bilan” (range A1)"),
        ] {
            assert_eq!(rows_append(lang, "Bilan", "A1", count), said);
        }
    }

    #[test]
    fn a_list_is_joined_in_the_readers_language() {
        assert_eq!(joined(Lang::Fr, &["a", "b", "c"]), "a, b et c");
        assert_eq!(joined(Lang::En, &["a", "b"]), "a and b");
        assert_eq!(joined(Lang::En, &["a"]), "a");
        assert_eq!(joined(Lang::En, &[] as &[&str]), "");
    }
}
