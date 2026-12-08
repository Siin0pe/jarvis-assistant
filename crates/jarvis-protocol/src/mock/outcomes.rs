//! Scripted answers to commands, as the core would give them, for the HUD's
//! demo mode (JAR-138): a demo page sends a command and reads one of these
//! instead of the core's answer. `cargo test` writes them as JSON fixtures
//! under `fixtures/outcomes/`, named after the command's `type`.

use crate::autostart::Autostart;
use crate::command::{Command, CommandError, CommandOutcome, CoreStatus};
use crate::ids::{ModelProfileId, NoticeId, PlanId, PluginId, SessionId};
use crate::mock::models::models_installed;
use crate::model::{ModelHealth, ModelProfile, ProfileKind};
use crate::permission::UserDecision;
use crate::permission::{Decision, PermissionRule, PermissionSettings, ValidationMode};
use crate::plugin::{
    EngineSurface, FrontSurface, McpServerDecl, PLUGIN_API, PluginInfo, PluginManifest, PluginMeta,
    PluginPermission, PluginState, Widget, WidgetSlot,
};
use crate::settings::{AudioDevice, CoreSettings};
use crate::shortcut::{ShortcutAction, ShortcutState, ShortcutStatus, Shortcuts};
use crate::theme::{Appearance, Theme};
use crate::voice::{Lang, ListenState, VoiceHealth, VoiceInfo, VoiceMode};

/// `status` of a core at rest, the model and the voice ready, after a
/// first conversation.
#[must_use]
pub fn status() -> CommandOutcome {
    CommandOutcome::Status {
        core: Box::new(at_rest()),
    }
}

/// The state of a core at rest that [`status`] answers.
#[must_use]
pub fn at_rest() -> CoreStatus {
    CoreStatus {
        listen: ListenState::Idle,
        voice_mode: VoiceMode::Listen,
        voice_output: true,
        session_id: Some(SessionId::new("019af3c2-5d10-7c4e-9b1a-3f2e8d6c4b20")),
        active_turn: None,
        pending_requests: Vec::new(),
        profile: ModelProfileId::new("standard"),
        model: ModelHealth::Ready,
        theme: Theme::default(),
        voice: Some(VoiceHealth::Ready),
        update: None,
        notices: Vec::new(),
        speaking: false,
        models: Some(models_installed()),
    }
}

/// `profile.list`: the standard profile of `docs/setup.md`'s example,
/// active, and a light one beside it (the settings' two cards, JAR-150).
#[must_use]
pub fn profile_list() -> CommandOutcome {
    let profile = |name: &str, kind, model: &str| ModelProfile {
        name: ModelProfileId::new(name),
        kind,
        base_url: "http://127.0.0.1:8080".to_owned(),
        model: model.to_owned(),
        mmproj: None,
        ctx_size: 32_768,
        local: true,
    };
    CommandOutcome::Profiles {
        profiles: vec![
            profile("standard", ProfileKind::Standard, "Qwen3.8-27B-Q4_K_M.gguf"),
            profile("light", ProfileKind::Light, "Qwen3.8-8B-Q4_K_M.gguf"),
        ],
        active: ModelProfileId::new("standard"),
    }
}

/// One built-in plugin of `plugin.list`, running, with one MCP server and
/// one widget: the settings' « Fonctions » list it (JAR-154), the full
/// screen's function chips show it (JAR-145).
fn plugin(
    name: &str,
    title: &str,
    description: &str,
    permissions: Vec<PluginPermission>,
    hosts: &[&str],
) -> PluginInfo {
    PluginInfo {
        manifest: PluginManifest {
            plugin: PluginMeta {
                id: PluginId::new(format!("jarvis.{name}")),
                name: title.to_owned(),
                description: description.to_owned(),
                version: "0.1.0".to_owned(),
                api: PLUGIN_API.to_owned(),
                default_enabled: true,
                permissions,
                hosts: hosts.iter().map(|&h| h.to_owned()).collect(),
            },
            engine: Some(EngineSurface {
                mcp: vec![McpServerDecl {
                    name: name.to_owned(),
                    bin: format!("jarvis-{name}"),
                }],
                skills: Some("skills/".to_owned()),
                hooks: Vec::new(),
                tools: Vec::new(),
            }),
            front: Some(FrontSurface {
                widgets: vec![Widget {
                    id: "popup".to_owned(),
                    entry: "widget.js".to_owned(),
                    slot: WidgetSlot::PanelLeft,
                    events: Vec::new(),
                    commands: Vec::new(),
                }],
            }),
            interface: None,
            settings: Vec::new(),
        },
        state: PluginState::Running,
    }
}

/// `plugin.list`: the first built-in plugins of spec §6.4, as the settings'
/// « Fonctions » mockup shows them, all running (JAR-154).
#[must_use]
pub fn plugin_list() -> CommandOutcome {
    use PluginPermission::{Files, Mail, Network, Office, Screen, SystemCommands};
    CommandOutcome::Plugins {
        plugins: vec![
            plugin(
                "websearch",
                "Recherche web",
                "Cherche sur le web et lit les pages utiles quand tu poses une question d'actualité.",
                vec![Network],
                &["api.search.brave.com"],
            ),
            plugin(
                "files",
                "Fichiers et écran",
                "Lit et modifie tes fichiers, lance des commandes, regarde une zone de l'écran. Seules les suppressions et les commandes te demandent ton accord.",
                vec![Files, Screen, SystemCommands],
                &[],
            ),
            plugin(
                "office",
                "Documents Office",
                "Rédige et retouche tes documents Word, PowerPoint et Excel en gardant leur mise en forme. Dans Word, tout passe en suivi des modifications.",
                vec![Office],
                &[],
            ),
            plugin(
                "mailtemplates",
                "Modèles d'e-mails",
                "Prépare un e-mail à partir de tes modèles et l'ouvre dans ta messagerie. N'envoie jamais rien seul.",
                vec![Files, Mail],
                &[],
            ),
        ],
    }
}

/// `profile.select`: accepted; the switch itself is reported by events
/// (`mock::scenarios::profile_switch`).
#[must_use]
pub fn profile_select() -> CommandOutcome {
    CommandOutcome::Accepted
}

/// `settings.get`: the defaults, read at revision 4 (JAR-151).
#[must_use]
pub fn settings_get() -> CommandOutcome {
    CommandOutcome::Settings {
        settings: CoreSettings {
            revision: 4,
            ..CoreSettings::default()
        },
    }
}

/// `audio.devices`: the system's microphone and a USB headset beside it.
#[must_use]
pub fn audio_devices() -> CommandOutcome {
    let device = |id: &str, name: &str, is_default| AudioDevice {
        id: id.to_owned(),
        name: name.to_owned(),
        is_default,
    };
    CommandOutcome::AudioDevices {
        devices: vec![
            device("alsa:default", "Microphone interne", true),
            device("alsa:usb-headset", "Casque USB", false),
        ],
    }
}

/// `autostart.get` and `autostart.set { enabled: true }`: Jarvis starts
/// with the computer (JAR-189).
#[must_use]
pub fn autostart_on() -> CommandOutcome {
    autostart(true, false)
}

/// `autostart.get` at the first launch: not started with the computer, and
/// the user never answered. Written as `autostart.ask.json`, for the demo of
/// the question: no command has that name.
#[must_use]
pub fn autostart_ask() -> CommandOutcome {
    autostart(false, true)
}

fn autostart(enabled: bool, ask: bool) -> CommandOutcome {
    CommandOutcome::Autostart {
        autostart: Autostart { enabled, ask },
    }
}

/// `shortcut.list`: the default keys, each one active (JAR-152).
#[must_use]
pub fn shortcut_list() -> CommandOutcome {
    let keys = Shortcuts::default();
    CommandOutcome::Shortcuts {
        shortcuts: ShortcutAction::ALL
            .into_iter()
            .map(|action| ShortcutStatus {
                action,
                keys: keys.keys(action).to_owned(),
                state: ShortcutState::Active,
            })
            .collect(),
    }
}

/// `shortcut.set`, answered in order as the shell's `ShortcutService`
/// answers « pause » given new keys three times (JAR-152): `J` alone types
/// text, so it is invalid; `Ctrl+Espace` is held by « Jarvis »; then
/// `Ctrl+Maj+J` is accepted (the last answer stands for any later call).
#[must_use]
pub fn shortcut_set() -> Vec<CommandOutcome> {
    vec![
        CommandOutcome::Rejected {
            error: CommandError::ShortcutInvalid {
                keys: "KeyJ".to_owned(),
            },
        },
        CommandOutcome::Rejected {
            error: CommandError::ShortcutInUse {
                keys: "Control+Space".to_owned(),
                action: ShortcutAction::Wake,
            },
        },
        CommandOutcome::Accepted,
    ]
}

/// `permission.settings` on Windows, the reference system (JAR-155): two
/// « always allow » of a confirmed tool, each on one exact value, one on a
/// tool asked only by the validation mode, the spec's protected folders and
/// one folder the user forbids.
#[must_use]
pub fn permission_settings() -> CommandOutcome {
    let rule = |tool: &str, value: Option<(&str, &str)>| PermissionRule {
        tool: tool.to_owned(),
        argument: value.map(|(argument, _)| argument.to_owned()),
        pattern: value.map(|(_, pattern)| pattern.to_owned()),
        effect: Decision::Allow,
    };
    let home = r"C:\Users\Lea";
    CommandOutcome::PermissionSettings {
        settings: PermissionSettings {
            revision: 3,
            validation: ValidationMode::Sensitive,
            rules: vec![
                rule("mail.send", Some(("/to", "paul.martin@exemple.fr"))),
                rule(
                    "files.delete",
                    Some((
                        "/path",
                        &format!(r"{home}\Documents\Brouillons\rapport-v1.docx"),
                    )),
                ),
                rule("web.search", None),
            ],
            protected_folders: vec![
                r"C:\Windows".to_owned(),
                r"C:\Program Files".to_owned(),
                r"C:\Program Files (x86)".to_owned(),
                r"C:\ProgramData".to_owned(),
                format!(r"{home}\AppData\Roaming\Microsoft"),
                format!(r"{home}\.ssh"),
            ],
            forbidden_folders: vec![format!(r"{home}\Documents\Banque")],
        },
        data_folder: format!(r"{home}\AppData\Local\Jarvis"),
    }
}

/// `permission.update`: accepted; the settings sent become the current
/// ones, one revision on.
#[must_use]
pub fn permission_update() -> CommandOutcome {
    CommandOutcome::Accepted
}

/// `plugin.enable`, `plugin.disable` and `theme.select`: accepted; the
/// change itself is reported by events (`plugin.state`, `theme.changed`).
#[must_use]
pub fn accepted() -> CommandOutcome {
    CommandOutcome::Accepted
}

/// The voices of `models.lock`, as `voice.list` gives them on a machine
/// that downloaded the default ones and not Coqui's (JAR-171).
#[must_use]
pub fn voices() -> Vec<VoiceInfo> {
    let voice = |id: &str, lang, name: &str, installed| VoiceInfo {
        id: id.to_owned(),
        lang,
        name: name.to_owned(),
        installed,
    };
    vec![
        voice("pocket-tts-fr-estelle", Lang::Fr, "Estelle", true),
        voice("pocket-tts-en-azelma", Lang::En, "Azelma", true),
        voice("vits-coqui-fr-css10", Lang::Fr, "Coqui CSS10", false),
    ]
}

/// `voice.list`: [`voices`].
#[must_use]
pub fn voice_list() -> CommandOutcome {
    CommandOutcome::Voices { voices: voices() }
}

/// Every scripted answer, by the `type` of the command it answers.
/// `notice.dismiss` is accepted as the core accepts it (`jarvis-core`'s
/// `status.rs`); the notice then closes by the core's `notice.closed`, which
/// a scripted stream does not send on a click.
#[must_use]
pub fn all() -> Vec<(&'static str, CommandOutcome)> {
    vec![
        (Command::Status.name(), status()),
        (Command::ProfileList.name(), profile_list()),
        // The card's answer (JAR-147): taken; `permission.decision` follows.
        (
            Command::PermissionDecide {
                plan_id: PlanId::new("plan-1"),
                decision: UserDecision::AllowOnce,
                rejected: Vec::new(),
            }
            .name(),
            CommandOutcome::Accepted,
        ),
        (
            Command::NoticeDismiss {
                id: NoticeId::new("notice-r1"),
            }
            .name(),
            CommandOutcome::Accepted,
        ),
        (Command::PluginList.name(), plugin_list()),
        (
            Command::ProfileSelect {
                profile: ModelProfileId::new("light"),
            }
            .name(),
            profile_select(),
        ),
        (Command::SettingsGet.name(), settings_get()),
        (
            Command::SettingsUpdate {
                settings: Box::default(),
            }
            .name(),
            CommandOutcome::Accepted,
        ),
        (Command::AudioDevices.name(), audio_devices()),
        (Command::VoiceList.name(), voice_list()),
        (
            Command::VoiceTest { lang: Lang::Fr }.name(),
            CommandOutcome::Accepted,
        ),
        (
            Command::VoiceOutput { enabled: true }.name(),
            CommandOutcome::Accepted,
        ),
        (Command::ShortcutList.name(), shortcut_list()),
        (Command::AutostartGet.name(), autostart_on()),
        (
            Command::AutostartSet { enabled: true }.name(),
            autostart_on(),
        ),
        ("autostart.ask", autostart_ask()),
        (Command::PermissionSettings.name(), permission_settings()),
        (
            Command::PermissionUpdate {
                settings: PermissionSettings {
                    revision: 0,
                    validation: ValidationMode::Sensitive,
                    rules: Vec::new(),
                    protected_folders: Vec::new(),
                    forbidden_folders: Vec::new(),
                },
            }
            .name(),
            permission_update(),
        ),
        (
            Command::PluginEnable {
                plugin_id: PluginId::new("jarvis.files"),
            }
            .name(),
            accepted(),
        ),
        (
            Command::PluginDisable {
                plugin_id: PluginId::new("jarvis.files"),
            }
            .name(),
            accepted(),
        ),
        (
            Command::ThemeSelect {
                theme: Theme {
                    plugin_id: None,
                    appearance: Appearance::Light,
                },
            }
            .name(),
            accepted(),
        ),
    ]
}

/// Scripted answers given in order, one per call, by the `type` of the
/// command they answer; the last one answers every later call. Written as
/// a JSON array.
#[must_use]
pub fn sequences() -> Vec<(&'static str, Vec<CommandOutcome>)> {
    vec![(
        Command::ShortcutSet {
            action: ShortcutAction::Pause,
            keys: String::new(),
        }
        .name(),
        shortcut_set(),
    )]
}

#[cfg(test)]
mod tests {
    use crate::command::CommandOutcome;

    /// The demo's plugins are manifests the core would load.
    #[test]
    fn listed_plugins_are_valid_manifests() {
        let CommandOutcome::Plugins { plugins } = super::plugin_list() else {
            panic!("plugin.list answers plugins");
        };
        assert_eq!(plugins.len(), 4);
        for plugin in plugins {
            plugin.manifest.validate().unwrap();
        }
    }

    /// Writes the answers as JSON fixtures for the HUD, next to the event
    /// streams (`TS_RS_EXPORT_DIR/fixtures/outcomes`).
    #[test]
    fn export_outcomes() {
        let Some(dir) = std::env::var_os("TS_RS_EXPORT_DIR") else {
            return;
        };
        let dir = std::path::Path::new(&dir).join("fixtures/outcomes");
        std::fs::create_dir_all(&dir).unwrap();
        for (name, outcome) in super::all() {
            let json = serde_json::to_string_pretty(&outcome).unwrap();
            std::fs::write(dir.join(format!("{name}.json")), json + "\n").unwrap();
        }
        for (name, outcomes) in super::sequences() {
            let json = serde_json::to_string_pretty(&outcomes).unwrap();
            std::fs::write(dir.join(format!("{name}.json")), json + "\n").unwrap();
        }
    }

    /// A command answered both ways would have two fixtures of one name.
    #[test]
    fn a_command_is_scripted_once() {
        let mut names: Vec<_> = super::all().into_iter().map(|(name, _)| name).collect();
        names.extend(super::sequences().into_iter().map(|(name, _)| name));
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
    }
}
