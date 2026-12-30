//! The permission gate's state: what a review reads, as one snapshot, and
//! the protected folders it is built with.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::Path;

use jarvis_protocol::{
    CONNECTION_OWNER_PREFIX, CORE_PLUGIN, KnownServices, Lang, MailUse, PermissionSettings,
    PluginId, ToolCall, ToolEffect, ToolOutcome, ToolRules,
};

use super::assess::{self, FolderKey};
use super::ports::{PathLookup, PathResolver};
use super::receipt::receipt;
use super::rules::Rules;

/// What a review reads, as one immutable snapshot: it never sees settings
/// half changed.
#[derive(Debug, Clone)]
pub(super) struct State {
    pub(super) settings: PermissionSettings,
    /// The settings' rules, checked.
    pub(super) rules: Rules,
    /// The settings' folder lists, canonical and folded once.
    pub(super) folders: FolderKeys,
    /// The tools of the enabled plugins.
    pub(super) policies: HashMap<(PluginId, String), ToolRules>,
    /// The tools of the plugins turned off since the start, for their
    /// receipts alone: a plugin turned off while its card was open still
    /// tells what was not done.
    pub(super) left: HashMap<(PluginId, String), ToolRules>,
}

impl State {
    /// The policy of `call`'s tool: the core's own or the manifest's.
    /// `None` when no manifest describes it: such a call never runs
    /// (ADR-0053).
    pub(super) fn policy(&self, call: &ToolCall) -> Option<Cow<'_, ToolRules>> {
        if assess::is_core(call) {
            return assess::core_policy(&call.tool).map(Cow::Owned);
        }
        self.policies
            .get(&(call.plugin_id.clone(), call.tool.clone()))
            .map(Cow::Borrowed)
    }

    /// Whether `call`'s result is text from outside (ADR-0030). With no
    /// policy (a plugin disabled while its call ran), what it returns is not
    /// known: it is.
    pub(super) fn untrusted_output(&self, call: &ToolCall) -> bool {
        self.policy(call)
            .is_none_or(|policy| policy.untrusted_output)
    }

    /// Whether `call` is of a plugin's tool whose manifest says it changes
    /// nothing. Never of a core tool: some that only read for the gate act
    /// for the user (`ui.show`, `listen.pause`).
    pub(super) fn changes_nothing(&self, call: &ToolCall) -> bool {
        !assess::is_core(call)
            && self.policy(call).is_some_and(|policy| match policy.effect {
                ToolEffect::Reads { .. }
                | ToolEffect::ReadsShallow { .. }
                | ToolEffect::ChangesNothing => true,
                ToolEffect::Changes { .. } => false,
            })
    }

    /// The arguments of `call` that name an object by an identifier a tool
    /// gave (ADR-0112); none for a tool no manifest lists.
    pub(super) fn ids(&self, call: &ToolCall) -> Vec<String> {
        self.policy(call)
            .map_or_default(|policy| policy.ids.clone())
    }

    /// Whether `call` only looks something up. An online account's tool is
    /// always a change that asks (ADR-0030); one Jarvis knows as a lookup has
    /// no receipt (`connections/words.rs`).
    pub(super) fn looks_up(&self, call: &ToolCall) -> bool {
        let online = call.plugin_id.as_str().starts_with(CONNECTION_OWNER_PREFIX);
        self.changes_nothing(call)
            || online
                && self.policy(call).is_some_and(|policy| {
                    matches!(policy.effect, ToolEffect::Changes { receipt: None, .. })
                })
    }

    /// Whether `tool` of `plugin` gives figures that change. Never a core
    /// tool, which no manifest lists.
    pub(super) fn live_data(&self, plugin: &PluginId, tool: &str) -> bool {
        self.policies
            .iter()
            .any(|((owner, name), policy)| policy.live_data && owner == plugin && name == tool)
    }

    /// What `tool` of `plugin` does for the user's mails. A plugin turned off
    /// while its call ran still tells: a mail it sent is not said unsent.
    pub(super) fn mail(&self, plugin: &PluginId, tool: &str) -> Option<MailUse> {
        self.policies
            .iter()
            .chain(&self.left)
            .find(|((owner, name), _)| owner == plugin && name == tool)
            .and_then(|(_, policy)| policy.mail)
    }

    /// Whether `tool` of `plugin` receives what the user said and may mark a
    /// refused call unrun (its manifest's `hearsRequest`, ADR-0182, ADR-0191).
    /// Never a core tool, which no manifest lists.
    pub(super) fn hears(&self, plugin: &PluginId, tool: &str) -> bool {
        if plugin.as_str() == CORE_PLUGIN {
            return false;
        }
        self.policies
            .iter()
            .find(|((owner, name), _)| owner == plugin && name == tool)
            .is_some_and(|(_, policy)| policy.hears_request)
    }

    /// Whether `tool` hears the user's request and changes something: a past
    /// call to it marks that earlier request as handled (`SaidTurn::done`).
    /// Kept after a plugin is turned off so an earlier turn still counts,
    /// while an active policy for the same owner shadows its stale entry.
    pub(super) fn changes_heard(&self, tool: &str) -> bool {
        let is_changing_heard = |policy: &ToolRules| {
            policy.hears_request && matches!(policy.effect, ToolEffect::Changes { .. })
        };
        self.policies.iter().any(|((owner, name), policy)| {
            owner.as_str() != CORE_PLUGIN && name == tool && is_changing_heard(policy)
        }) || self.left.iter().any(|((owner, name), policy)| {
            owner.as_str() != CORE_PLUGIN
                && name == tool
                && !self.policies.keys().any(|(p, n)| p == owner && n == name)
                && is_changing_heard(policy)
        })
    }

    /// The argument of `tool` of `plugin` that takes the path of a file with
    /// this `extension`, when it opens such a file (ADR-0126).
    pub(super) fn opens(&self, plugin: &PluginId, tool: &str, extension: &str) -> Option<String> {
        self.policies
            .iter()
            .find(|((owner, name), _)| owner == plugin && name == tool)
            .and_then(|(_, rules)| rules.opens.as_ref())
            .filter(|opener| opener.extensions.iter().any(|known| known == extension))
            .map(|opener| opener.argument.clone())
    }

    /// The path of the file `call` reads, when its tool opens the user's files
    /// (ADR-0126).
    pub(super) fn reads_file(&self, call: &ToolCall) -> Option<String> {
        let rules = self.policy(call)?;
        let opener = rules.opens.as_ref()?;
        let path = call.arguments.get(&opener.argument)?.as_str()?;
        Some(path.to_owned())
    }

    /// The sentence that says the wait of `call`, in `lang`, when its tool
    /// is slow (ADR-0108).
    pub(super) fn slow(&self, call: &ToolCall, lang: Lang) -> Option<String> {
        let policy = self.policy(call)?;
        policy.effect.slow().map(|slow| slow.get(lang).to_owned())
    }

    /// What the user is told of `call`, ended as `outcome` (ADR-0132): `None`
    /// for a tool that changes nothing, or that no manifest describes.
    pub(super) fn receipt(
        &self,
        call: &ToolCall,
        outcome: ToolOutcome,
        name: Option<&str>,
        lang: Lang,
        known: &KnownServices,
    ) -> Option<String> {
        let policy = self.policy(call).or_else(|| {
            self.left
                .get(&(call.plugin_id.clone(), call.tool.clone()))
                .map(Cow::Borrowed)
        })?;
        receipt(call, &policy, outcome, name, lang, known)
    }

    /// The tool `name` as the card names it in `lang`: its label, as the
    /// user reads it in « Fonctions »; its name for a tool no manifest
    /// labels.
    pub(super) fn named(&self, name: &str, lang: Lang) -> String {
        if let Some(label) = assess::core_policy(name).and_then(|rules| rules.label) {
            return label.get(lang).to_owned();
        }
        self.policies
            .iter()
            .find(|((_, tool), _)| tool == name)
            .and_then(|(_, rules)| rules.label.as_ref())
            .map_or_else(|| name.to_owned(), |label| label.get(lang).to_owned())
    }
}

/// The folder lists of the settings, canonical and folded: built when the
/// settings change, so that a call folds only its own path.
#[derive(Debug, Clone)]
pub(super) struct FolderKeys {
    /// The protected folders: asked. The data folder is not one of them: it
    /// is refused, never asked (ADR-0028).
    pub(super) protected: Vec<FolderKey>,
    /// The folders the user forbids: refused, never asked.
    pub(super) forbidden: Vec<FolderKey>,
}

impl FolderKeys {
    /// The keys of `settings`' lists. Blocking: it resolves paths on the
    /// file system.
    pub(super) fn of(
        resolver: &dyn PathResolver,
        settings: &PermissionSettings,
    ) -> std::io::Result<Self> {
        Ok(Self {
            protected: keys(resolver, &settings.protected_folders)?,
            forbidden: keys(resolver, &settings.forbidden_folders)?,
        })
    }
}

/// The keys of `folders`, canonical and folded.
fn keys(resolver: &dyn PathResolver, folders: &[String]) -> std::io::Result<Vec<FolderKey>> {
    folders
        .iter()
        .map(|folder| {
            resolver
                .canonicalize(folder, PathLookup::Exact)
                .map(|canonical| FolderKey::new(Path::new(&canonical)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{FileOpener, Localized, PluginId, ToolEffect};

    use super::*;
    use crate::permissions::test_support::call;

    fn state() -> State {
        State {
            settings: PermissionSettings {
                revision: 0,
                rules: Vec::new(),
                protected_folders: Vec::new(),
                forbidden_folders: Vec::new(),
                folder_deletion: false,
            },
            rules: Rules::default(),
            folders: FolderKeys {
                protected: Vec::new(),
                forbidden: Vec::new(),
            },
            policies: HashMap::new(),
            left: HashMap::new(),
        }
    }

    #[test]
    fn a_plugin_turned_off_still_tells_what_its_tool_did_for_mails() {
        let mut state = state();
        let plugin = PluginId::new("acme.post");
        state.left.insert(
            (plugin.clone(), "post.deliver".to_owned()),
            ToolRules {
                mail: Some(MailUse::Sends),
                ..assess::core_policy("settings.set").expect("a core tool")
            },
        );
        assert_eq!(state.mail(&plugin, "post.deliver"), Some(MailUse::Sends));
        assert_eq!(state.mail(&plugin, "post.read"), None);
    }

    #[test]
    fn hears_and_changes_heard_follow_hears_request_and_effect() {
        let mut state = state();
        let plugin = PluginId::new("jarvis.reminders");
        let other = PluginId::new("jarvis.notes");
        let change = ToolEffect::Changes {
            confirm: None,
            receipt: None,
        };
        for (owner, name, hears_request, effect) in [
            (&plugin, "reminders.create", true, change.clone()),
            (
                &plugin,
                "reminders.list",
                true,
                ToolEffect::Reads { slow: None },
            ),
            (&plugin, "reminders.peek", true, ToolEffect::ChangesNothing),
            (&other, "notes.add", false, change),
        ] {
            state.policies.insert(
                (owner.clone(), name.to_owned()),
                ToolRules {
                    hears_request,
                    effect,
                    ..assess::core_policy("ui.show").expect("a core tool")
                },
            );
        }
        assert!(state.hears(&plugin, "reminders.create"));
        assert!(state.hears(&plugin, "reminders.list"));
        assert!(!state.hears(&other, "reminders.create"));
        assert!(!state.hears(&other, "notes.add"));
        assert!(!state.hears(&plugin, "unknown"));
        assert!(state.changes_heard("reminders.create"));
        assert!(!state.changes_heard("reminders.list"));
        assert!(!state.changes_heard("reminders.peek"));
        assert!(!state.changes_heard("notes.add"));
        assert!(!state.changes_heard("unknown"));
    }

    #[test]
    fn changes_heard_keeps_disabled_plugins_and_shadows_only_their_own_owner() {
        let mut state = state();
        let reminders = PluginId::new("jarvis.reminders");
        let other = PluginId::new("jarvis.notes");
        let change = ToolEffect::Changes {
            confirm: None,
            receipt: None,
        };
        let rule = |hears_request, effect| ToolRules {
            hears_request,
            effect,
            ..assess::core_policy("ui.show").expect("a core tool")
        };
        // A disabled plugin's changing tool that hears still counts.
        state.left.insert(
            (reminders.clone(), "reminders.create".to_owned()),
            rule(true, change.clone()),
        );
        assert!(state.changes_heard("reminders.create"));
        // Another owner with the same tool name does not hide it.
        state
            .policies
            .insert((other, "reminders.create".to_owned()), rule(false, change));
        assert!(state.changes_heard("reminders.create"));
        // Re-registering the same owner without `hearsRequest` shadows `left`.
        state.policies.insert(
            (reminders, "reminders.create".to_owned()),
            rule(false, ToolEffect::Reads { slow: None }),
        );
        assert!(!state.changes_heard("reminders.create"));
    }

    #[test]
    fn a_core_tool_keeps_the_core_policy_even_if_a_plugin_names_it() {
        let mut state = state();
        // A plugin may not give `settings.set` a policy of its own.
        state.policies.insert(
            (PluginId::new(CORE_PLUGIN), "settings.set".to_owned()),
            ToolRules {
                untrusted_output: true,
                live_data: false,
                opens: None,
                ids: Vec::new(),
                always_allow_by: None,
                content_by: None,
                ..assess::core_policy("settings.set").expect("a core tool")
            },
        );
        let policy = state.policy(&call(CORE_PLUGIN, "settings.set")).unwrap();
        assert!(
            !policy.untrusted_output,
            "the core's own policy, not the plugin's"
        );
        assert_eq!(policy.always_allow_by.as_deref(), Some("/key"));
    }

    #[test]
    fn a_lookup_of_an_online_account_is_told_from_its_changes() {
        let owner = format!("{CONNECTION_OWNER_PREFIX}1");
        let mut state = state();
        for (tool, receipt) in [
            ("get_message", None),
            (
                "trash_message",
                Some(crate::messages::localized(
                    crate::messages::online_action_done,
                )),
            ),
        ] {
            state.policies.insert(
                (PluginId::new(&owner), tool.to_owned()),
                ToolRules {
                    effect: ToolEffect::Changes {
                        confirm: None,
                        receipt,
                    },
                    ..assess::core_policy("settings.set").expect("a core tool")
                },
            );
        }
        assert!(state.looks_up(&call(&owner, "get_message")));
        assert!(!state.looks_up(&call(&owner, "trash_message")));
        assert!(!state.looks_up(&call(&owner, "unknown")));
    }

    #[test]
    fn an_unknown_core_tool_has_no_policy_and_never_runs() {
        // As a plugin's tool with no manifest (ADR-0053): the gate refuses
        // a call it has no policy for, and reads its result as untrusted.
        let state = state();
        let unknown = call(CORE_PLUGIN, "files.wipe");
        assert_eq!(state.policy(&unknown), None);
        assert!(state.untrusted_output(&unknown));
    }

    #[test]
    fn a_tool_of_another_plugin_with_no_manifest_has_no_policy() {
        let state = state();
        assert_eq!(state.policy(&call("jarvis.mail", "mail.send")), None);
    }

    #[test]
    fn the_folder_keys_keep_the_lists_order_and_emptiness() {
        #[derive(Debug)]
        struct Same;
        impl PathResolver for Same {
            fn canonicalize(&self, path: &str, _lookup: PathLookup) -> std::io::Result<String> {
                Ok(path.to_owned())
            }

            fn holds_entries(&self, _path: &str) -> std::io::Result<bool> {
                Ok(false)
            }
        }
        let settings = PermissionSettings {
            revision: 0,
            rules: Vec::new(),
            protected_folders: vec!["/b".to_owned(), "/a".to_owned(), "/b".to_owned()],
            forbidden_folders: Vec::new(),
            folder_deletion: false,
        };
        let keys = FolderKeys::of(&Same, &settings).unwrap();
        let expected = ["/b", "/a", "/b"].map(|folder| FolderKey::new(Path::new(folder)));
        assert_eq!(keys.protected, expected);
        assert_eq!(keys.forbidden, [] as [FolderKey; 0]);
    }

    #[test]
    fn a_result_with_no_policy_is_taken_for_text_from_outside() {
        let state = state();
        assert!(state.untrusted_output(&call("jarvis.web", "web.fetch")));
        // A core tool is trusted unless it says otherwise; a name that is
        // none has no policy either.
        assert!(!state.untrusted_output(&call(CORE_PLUGIN, "ui.show")));
        assert!(state.untrusted_output(&call(CORE_PLUGIN, "connections.find")));
        assert!(state.untrusted_output(&call(CORE_PLUGIN, "web.fetch")));
    }

    #[test]
    fn only_a_plugins_tool_whose_manifest_says_so_changes_nothing() {
        let mut state = state();
        for (tool, effect) in [
            ("reminders.list", ToolEffect::Reads { slow: None }),
            ("files.list", ToolEffect::ReadsShallow { slow: None }),
            ("mail.fill", ToolEffect::ChangesNothing),
            (
                "reminders.cancel",
                ToolEffect::Changes {
                    confirm: None,
                    receipt: None,
                },
            ),
        ] {
            state.policies.insert(
                (PluginId::new("jarvis.some"), tool.to_owned()),
                ToolRules {
                    effect,
                    ..assess::core_policy("ui.show").expect("a core tool")
                },
            );
        }
        let nothing = |plugin, tool| state.changes_nothing(&call(plugin, tool));
        assert!(nothing("jarvis.some", "reminders.list"));
        assert!(nothing("jarvis.some", "files.list"));
        assert!(nothing("jarvis.some", "mail.fill"));
        assert!(!nothing("jarvis.some", "reminders.cancel"));
        // No manifest: not known. A core read may act (« pause »).
        assert!(!nothing("jarvis.some", "other.tool"));
        assert!(!nothing(CORE_PLUGIN, "listen.pause"));
    }

    #[test]
    fn a_tool_opens_the_kinds_its_manifest_lists_for_its_own_plugin() {
        let mut state = state();
        let files = PluginId::new("jarvis.files");
        state.policies.insert(
            (files.clone(), "files.read".to_owned()),
            ToolRules {
                opens: Some(FileOpener {
                    argument: "path".to_owned(),
                    extensions: vec!["png".to_owned(), "txt".to_owned()],
                }),
                ..assess::core_policy("ui.show").expect("a core tool")
            },
        );
        let opens = |plugin: &PluginId, tool, extension| state.opens(plugin, tool, extension);
        assert_eq!(opens(&files, "files.read", "txt").as_deref(), Some("path"));
        assert_eq!(opens(&files, "files.read", "docx"), None);
        assert_eq!(opens(&files, "files.list", "txt"), None);
        let other = PluginId::new("jarvis.other");
        assert_eq!(opens(&other, "files.read", "txt"), None);

        // The file such a tool reads, whatever its kind.
        let mut read = call("jarvis.files", "files.read");
        assert_eq!(state.reads_file(&read), None);
        read.arguments = serde_json::json!({ "path": "/home/me/notes.conf" });
        assert_eq!(
            state.reads_file(&read).as_deref(),
            Some("/home/me/notes.conf")
        );
        read.tool = "files.list".to_owned();
        assert_eq!(state.reads_file(&read), None);
    }

    #[test]
    fn a_core_tool_is_named_by_its_label_in_the_turns_language() {
        let state = state();
        assert_eq!(
            state.named("connections.find", Lang::Fr),
            "Chercher un serveur"
        );
        assert_eq!(state.named("connections.find", Lang::En), "Find a server");
        assert_eq!(state.named("other.tool", Lang::Fr), "other.tool");
    }

    #[test]
    fn a_slow_tool_says_its_wait_in_the_turns_language() {
        let mut state = state();
        let look = ToolRules {
            effect: ToolEffect::Reads {
                slow: Some(Localized::en_fr(
                    "I'm looking at your screen.",
                    "Je regarde ton écran.",
                )),
            },
            ..assess::core_policy("ui.show").expect("a core tool")
        };
        // The same read, with no wait sentence.
        let list = assess::core_policy("ui.show").expect("a core tool");
        let screen = PluginId::new("jarvis.screen");
        state
            .policies
            .insert((screen.clone(), "screen.look".to_owned()), look);
        state
            .policies
            .insert((screen, "screen.list".to_owned()), list);
        let looked = call("jarvis.screen", "screen.look");
        assert_eq!(
            state.slow(&looked, Lang::Fr).as_deref(),
            Some("Je regarde ton écran.")
        );
        assert_eq!(
            state.slow(&looked, Lang::En).as_deref(),
            Some("I'm looking at your screen.")
        );
        assert_eq!(
            state.slow(&call("jarvis.screen", "screen.list"), Lang::Fr),
            None
        );
        // A call with no policy never runs: nothing to say.
        assert_eq!(state.slow(&call("jarvis.web", "web.fetch"), Lang::Fr), None);
    }
}
