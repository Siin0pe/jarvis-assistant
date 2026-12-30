//! What the card shows of one call besides its summary: the exact
//! value the user approves, the folder it acts in, and whether « always
//! allow » is offered, so the HUD offers it only when the gate would add a
//! rule.

use jarvis_protocol::{AlwaysOffer, PermissionReason, ToolCall, ToolRules};

use crate::permissions::always::always_allow;

/// What the card shows of a call, beyond its summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Shown {
    /// The exact value approved.
    pub(super) value: Option<String>,
    /// The folder it acts in.
    pub(super) folder: Option<String>,
    /// Whether « always allow » is offered.
    pub(super) always: AlwaysOffer,
}

/// What the card shows of `call` (its paths already canonical), asked or
/// not (`needs_validation`), for the reason `reason`.
pub(super) fn shown(
    call: &ToolCall,
    policy: &ToolRules,
    needs_validation: bool,
    reason: Option<PermissionReason>,
) -> Shown {
    // The argument that says what the call acts on.
    let pointer = policy
        .always_allow_by
        .as_ref()
        .or(policy.paths.first())
        .or(policy
            .effect
            .confirmation()
            .and_then(|confirmation| confirmation.when.as_ref()));
    let text = |pointer: &str| {
        call.arguments
            .pointer(pointer)
            .and_then(|value| value.as_str())
            .map(str::to_owned)
    };
    let value = pointer.and_then(|pointer| text(pointer));
    let folder = policy
        .paths
        .iter()
        .find(|path| Some(*path) != pointer)
        .and_then(|path| text(path));
    // A protected folder (ADR-0028) or a sensitive setting runs this time
    // only, whatever the tool: the gate adds no rule for it
    // (`PermissionGate::verdicts`).
    let always = if !needs_validation || reason.is_some_and(PermissionReason::this_time_only) {
        AlwaysOffer::Never
    } else {
        always_allow(call).map_or(AlwaysOffer::Never, |_| AlwaysOffer::Tool)
    };
    Shown {
        value,
        folder,
        always,
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{PluginId, ToolCallId};
    use serde_json::{Value, json};

    use jarvis_protocol::{ToolAccess, ToolPolicy};

    use super::*;

    fn call(tool: &str, arguments: Value) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new("jarvis.system"),
            tool: tool.to_owned(),
            arguments,
            decision: None,
            summary: None,
            label: None,
        }
    }

    fn policy(confirm: Option<PermissionReason>, paths: &[&str], by: Option<&str>) -> ToolRules {
        ToolRules::try_from(raw(confirm, paths, by)).expect("a valid policy")
    }

    fn raw(confirm: Option<PermissionReason>, paths: &[&str], by: Option<&str>) -> ToolPolicy {
        ToolPolicy {
            ids: Vec::new(),
            name: "t".to_owned(),
            confirm,
            confirm_when: None,
            access: ToolAccess::Changes,
            summary: None,
            paths: paths.iter().map(|&path| path.to_owned()).collect(),
            path_lookup: None,
            always_allow_by: by.map(str::to_owned),
            content_by: None,
            untrusted_output: false,
            hears_request: false,
            mail: None,
            opens: Vec::new(),
            slow: None,
            receipt: None,
            suggestion: None,
            label: None,
            card: Vec::new(),
        }
    }

    #[test]
    fn a_command_shows_its_value_and_folder_and_keeps_its_tool() {
        let run = call(
            "system.run",
            json!({ "command": "npm test -- --timeout=20000", "cwd": "/home/me/projets/api" }),
        );
        let policy = policy(
            Some(PermissionReason::SystemCommand),
            &["/cwd"],
            Some("/command"),
        );
        let shown = shown(&run, &policy, true, Some(PermissionReason::SystemCommand));
        assert_eq!(shown.value.as_deref(), Some("npm test -- --timeout=20000"));
        assert_eq!(shown.folder.as_deref(), Some("/home/me/projets/api"));
        assert_eq!(shown.always, AlwaysOffer::Tool);
    }

    #[test]
    fn a_deletion_shows_its_path_and_no_other_folder() {
        let delete = call("files.delete", json!({ "path": "/home/me/brouillon.docx" }));
        let policy = policy(Some(PermissionReason::DeleteFile), &["/path"], None);
        let shown = shown(&delete, &policy, true, Some(PermissionReason::DeleteFile));
        assert_eq!(shown.value.as_deref(), Some("/home/me/brouillon.docx"));
        assert_eq!(shown.folder, None);
        assert_eq!(shown.always, AlwaysOffer::Tool);
    }

    #[test]
    fn a_protected_folder_is_never_kept() {
        let delete = call("files.delete", json!({ "path": "/home/me/.ssh/config" }));
        let policy = policy(Some(PermissionReason::DeleteFile), &["/path"], None);
        let shown = shown(
            &delete,
            &policy,
            true,
            Some(PermissionReason::ProtectedFolder),
        );
        assert_eq!(shown.always, AlwaysOffer::Never);
    }

    #[test]
    fn a_tool_with_nothing_to_confirm_is_kept_whole() {
        let snooze = call("reminders.snooze", json!({ "id": "rem-1" }));
        let policy = policy(None, &[], None);
        assert_eq!(
            shown(&snooze, &policy, true, None).always,
            AlwaysOffer::Tool
        );
        assert_eq!(shown(&snooze, &policy, true, None).value, None);
    }

    #[test]
    fn a_call_not_asked_offers_nothing() {
        let delete = call("files.delete", json!({ "path": "/home/me/a.txt" }));
        let policy = policy(Some(PermissionReason::DeleteFile), &["/path"], None);
        assert_eq!(
            shown(&delete, &policy, false, None).always,
            AlwaysOffer::Never
        );
    }

    #[test]
    fn a_mail_sent_offers_no_always() {
        let mail = call("mail.send", json!({ "to": ["paul@example.org"] }));
        let policy = policy(Some(PermissionReason::SendMail), &[], Some("/to"));
        let shown = shown(&mail, &policy, true, Some(PermissionReason::SendMail));
        assert_eq!(shown.value, None);
        assert_eq!(shown.always, AlwaysOffer::Never);
    }

    #[test]
    fn a_second_path_shows_the_folder_the_call_acts_in() {
        let mv = call(
            "files.move",
            json!({ "from": "/home/me/a.txt", "to": "/home/me/done/a.txt" }),
        );
        let policy = policy(None, &["/from", "/to"], Some("/from"));
        let shown = shown(&mv, &policy, true, None);
        assert_eq!(shown.value.as_deref(), Some("/home/me/a.txt"));
        assert_eq!(shown.folder.as_deref(), Some("/home/me/done/a.txt"));
        assert_eq!(shown.always, AlwaysOffer::Tool);
    }

    #[test]
    fn a_confirmed_tool_shows_the_value_that_makes_it_ask() {
        let invite = call("agenda.create", json!({ "with": "paul@example.org" }));
        let policy = ToolRules::try_from(ToolPolicy {
            confirm_when: Some("/with".to_owned()),
            ..raw(Some(PermissionReason::Invite), &[], None)
        })
        .expect("a valid policy");
        let shown = shown(&invite, &policy, true, Some(PermissionReason::Invite));
        assert_eq!(shown.value.as_deref(), Some("paul@example.org"));
        assert_eq!(shown.folder, None);
        assert_eq!(shown.always, AlwaysOffer::Tool);
    }
}
