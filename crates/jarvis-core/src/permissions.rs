//! [`PermissionGate`]: every tool call goes through it (spec §6.6, ADR-0239,
//! ADR-0239, ADR-0240). It refuses a path in Jarvis's data or installation
//! folder (ADR-0240), asks for one in a protected folder, announces the plan
//! of a step (`tool.plan`), asks « Je continue ? » on a card when a call
//! needs the user's validation (`permission.request`), and waits for
//! `permission.decide`. A refusal, or
//! no answer before the turn ends, runs nothing.

mod always;
mod assess;
mod card;
mod connections_card;
mod content;
mod named_card;
mod own;
mod plugins_card;
mod ports;
mod receipt;
mod review;
mod rules;
mod sending_card;
mod session_card;
mod settings_card;
mod spoken;
mod state;
#[cfg(test)]
mod test_support;
mod untrusted;

use std::collections::HashMap;
use std::convert::Infallible;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use arc_swap::ArcSwap;
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, KnownServices, Lang, NoticeLevel, PermissionRequest,
    PermissionRule, PermissionSettings, PermissionStore, PlanId, PlannedCall, ToolCall, TurnId,
    UserDecision,
};
use parking_lot::Mutex;
use tokio::sync::watch;

use crate::agent::{Reviewed, Verdict};
use crate::events::{Delivery, EventBus};
use crate::messages;
use crate::orchestrator::{Cards, SpokenAnswer};
use assess::Assessed;
use card::{Answer, OpenCards};
pub use own::OwnFolders;
pub use ports::{ObjectReader, PathLookup, PathResolver};
use rules::Rules;
use state::{FolderKeys, State};

/// The permission gate of the core.
#[derive(Clone)]
pub struct PermissionGate {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for PermissionGate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PermissionGate")
            .field("settings", &self.inner.state.load().settings)
            .finish_non_exhaustive()
    }
}

struct Inner {
    bus: EventBus,
    known: Arc<KnownServices>,
    resolver: Arc<dyn PathResolver>,
    objects: OnceLock<Arc<dyn ObjectReader>>,
    store: Arc<dyn PermissionStore>,
    /// The Jarvis data folder, canonical: a path in it is refused, whatever
    /// the settings say and the user answers (ADR-0240).
    data_dir: Arc<assess::FolderKey>,
    /// The models folder, canonical when its disk is there, else as
    /// configured: refused like the data folder, even absent (ADR-0243).
    models_dir: Arc<assess::FolderKey>,
    /// The installation's folders, canonical: refused like the data folder
    /// (ADR-0240).
    installation: Arc<[assess::FolderKey]>,
    /// What the system or a shell runs by itself, canonical when it can be
    /// resolved, else as given: a change to it is asked (ADR-0240).
    startup: OnceLock<Arc<[assess::FolderKey]>>,
    /// The data folder as the user reads it, for `permission.settings`.
    data_folder: String,
    /// The current state: read without a lock (a review takes a snapshot
    /// and keeps it), replaced at once by a change.
    state: ArcSwap<State>,
    /// Held by a change, from reading the state to publishing the new one:
    /// changes run one at a time and none is lost.
    changing: Mutex<()>,
    /// The cards waiting for an answer.
    open: OpenCards,
    /// Held while saving: the saves run one at a time, each of the settings
    /// as they are once it holds it, so the last one written is the newest.
    saving: tokio::sync::Mutex<()>,
    /// Bumped whenever the gate's rules or tool policies change, so a
    /// background reader drops or refreshes its data at once (ADR-0237).
    changes: watch::Sender<u64>,
}

impl PermissionGate {
    /// A gate applying `settings`, read at start from `permissions.toml`
    /// (or the defaults), recording changes through `store`. A path in one
    /// of Jarvis's `own` folders, its data, its models or its installation,
    /// is refused whatever the settings say.
    ///
    /// # Errors
    ///
    /// When a protected folder or one of Jarvis's own folders cannot be
    /// resolved, or a rule is refused (`InvalidData`: it names no tool, so it
    /// could never match): Jarvis cannot read its settings. A models folder
    /// that cannot be resolved yet is kept as written, so a missing disk does
    /// not stop the start (ADR-0243).
    pub fn new(
        bus: EventBus,
        resolver: Arc<dyn PathResolver>,
        store: Arc<dyn PermissionStore>,
        own: OwnFolders<'_>,
        settings: PermissionSettings,
        known: Arc<KnownServices>,
    ) -> std::io::Result<Self> {
        let data_folder = resolver.canonicalize(own.data, PathLookup::Exact)?;
        let data_dir = Arc::new(assess::FolderKey::new(Path::new(&data_folder)));
        let models = match resolver.canonicalize(own.models, PathLookup::Exact) {
            Ok(canonical) => assess::FolderKey::new(Path::new(&canonical)),
            Err(err) => {
                tracing::warn!(
                    %err,
                    "the models folder cannot be resolved; guarding its configured path"
                );
                assess::FolderKey::new(Path::new(own.models))
            }
        };
        let models_dir = Arc::new(models);
        // An installation folder that cannot be resolved stops the start, as
        // the data folder does: a gate that guards less is not started.
        let installation = own
            .installation
            .iter()
            .map(|folder| {
                resolver
                    .canonicalize(folder, PathLookup::Exact)
                    .map(|canonical| assess::FolderKey::new(Path::new(&canonical)))
            })
            .collect::<std::io::Result<Arc<[_]>>>()?;
        let folders = FolderKeys::of(resolver.as_ref(), &settings)?;
        let rules = Rules::new(&settings.rules)
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
        Ok(Self {
            inner: Arc::new(Inner {
                bus,
                known,
                resolver,
                objects: OnceLock::new(),
                store,
                data_dir,
                models_dir,
                installation,
                startup: OnceLock::new(),
                data_folder,
                state: ArcSwap::from_pointee(State {
                    settings,
                    rules,
                    folders,
                    policies: HashMap::new(),
                    left: HashMap::new(),
                }),
                changing: Mutex::new(()),
                open: OpenCards::default(),
                saving: tokio::sync::Mutex::new(()),
                changes: watch::channel(0).0,
            }),
        })
    }

    /// Sets the port to the server that answers for a call: it refuses what
    /// a card could not show, names an online object and words its card
    /// (for example a file's title, ADR-0238).
    #[must_use]
    pub fn with_objects(self, objects: Arc<dyn ObjectReader>) -> Self {
        if self.inner.objects.set(objects).is_err() {
            tracing::warn!("the permission gate already has an object reader");
        }
        self
    }

    /// Sets the files and folders the system or a shell runs by itself: a
    /// change to one is asked every time, as it chooses what runs later with
    /// no card; reading one is not. They are not settings: a
    /// `permissions.toml` written earlier is guarded too. One that cannot be
    /// resolved is guarded as written. Blocking, at the start.
    #[must_use]
    pub fn with_startup(self, places: &[String]) -> Self {
        let keys = places
            .iter()
            .map(|place| {
                let canonical = self.inner.resolver.canonicalize(place, PathLookup::Exact);
                let canonical = canonical.as_ref().unwrap_or(place);
                assess::FolderKey::new(Path::new(canonical))
            })
            .collect();
        if self.inner.startup.set(keys).is_err() {
            tracing::warn!("the permission gate already has its startup places");
        }
        self
    }

    /// Forgets the rules of `tools`, the tools of a removed connection
    /// (ADR-0239): another server's tool of the same name keeps its default
    /// permission, and every other rule stays. Nothing is recorded when no
    /// rule named one of them.
    pub async fn forget_tools(&self, tools: &[String]) {
        if tools.is_empty() {
            return;
        }
        let forgotten = self
            .change(|state| {
                if !state.rules.forget(tools) {
                    return Ok::<_, Infallible>(false);
                }
                state
                    .settings
                    .rules
                    .retain(|rule| !tools.contains(&rule.tool));
                state.settings.revision = state.settings.revision.wrapping_add(1);
                Ok(true)
            })
            .unwrap_or_else(|never| match never {});
        if !forgotten {
            return;
        }
        self.notify_changed();
        self.record().await;
    }

    /// Handles `permission.decide`, `permission.settings` and
    /// `permission.update`; gives any other command back.
    ///
    /// # Errors
    ///
    /// The command itself, when it is not one of the gate's.
    pub async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        let result = match command {
            Command::PermissionDecide {
                plan_id,
                decision,
                rejected,
            } => self.inner.open.decide(&plan_id, decision, rejected),
            Command::PermissionSettings => {
                return Ok(CommandOutcome::PermissionSettings {
                    settings: self.inner.state.load().settings.clone(),
                    data_folder: self.inner.data_folder.clone(),
                });
            }
            Command::PermissionUpdate { settings } => self.update(settings).await,
            other => return Err(other),
        };
        Ok(match result {
            Ok(()) => CommandOutcome::Accepted,
            Err(error) => CommandOutcome::Rejected { error },
        })
    }

    /// Replaces the settings (`permission.update`), then records them. The
    /// rules are checked and the folders resolved first, off the async
    /// threads and outside the lock; the revision is then checked and the
    /// settings applied at once, under it.
    async fn update(&self, settings: PermissionSettings) -> Result<(), CommandError> {
        let invalid = |reason: String| CommandError::InvalidArgument { reason };
        let rules = Rules::new(&settings.rules).map_err(|err| invalid(err.to_string()))?;
        let resolver = Arc::clone(&self.inner.resolver);
        // The settings move to the blocking thread and back: nothing copied.
        let (settings, folders) = tokio::task::spawn_blocking(move || {
            let folders = FolderKeys::of(resolver.as_ref(), &settings)?;
            Ok::<_, std::io::Error>((settings, folders))
        })
        .await
        .map_err(|err| invalid(err.to_string()))?
        .map_err(|err| invalid(format!("a folder cannot be resolved: {err}")))?;
        self.change(|state| {
            let current = state.settings.revision;
            if settings.revision != current {
                return Err(CommandError::Conflict { current });
            }
            state.settings = PermissionSettings {
                revision: current.wrapping_add(1),
                ..settings
            };
            state.rules = rules;
            state.folders = folders;
            Ok(())
        })?;
        self.notify_changed();
        self.record().await;
        Ok(())
    }

    /// Applies `change` to a copy of the state and publishes it, unless it
    /// fails. Changes run one at a time; a review meanwhile keeps the
    /// snapshot it took.
    fn change<T, E>(&self, change: impl FnOnce(&mut State) -> Result<T, E>) -> Result<T, E> {
        let _one_at_a_time = self.inner.changing.lock();
        let mut state = State::clone(&self.inner.state.load());
        let value = change(&mut state)?;
        self.inner.state.store(Arc::new(state));
        Ok(value)
    }

    /// Signals subscribers that the gate's rules or policies changed.
    fn notify_changed(&self) {
        self.inner
            .changes
            .send_modify(|version| *version = version.wrapping_add(1));
    }

    /// Assesses each call of a step on a blocking thread, on a snapshot of
    /// the state: resolving paths reads the file system, and no lock is held
    /// meanwhile. If that thread panics, nothing is reviewed, so nothing
    /// runs.
    async fn assess(&self, calls: Vec<ToolCall>, lang: Lang) -> Vec<Assessed> {
        self.assess_with(self.inner.state.load_full(), calls, lang)
            .await
    }

    /// Assesses `calls` against `state`, already snapshotted by the caller.
    async fn assess_with(
        &self,
        state: Arc<State>,
        calls: Vec<ToolCall>,
        lang: Lang,
    ) -> Vec<Assessed> {
        let resolver = Arc::clone(&self.inner.resolver);
        let data_dir = Arc::clone(&self.inner.data_dir);
        let models_dir = Arc::clone(&self.inner.models_dir);
        let installation = Arc::clone(&self.inner.installation);
        let startup = self.inner.startup.get().cloned().unwrap_or_default();
        let known = Arc::clone(&self.inner.known);
        tokio::task::spawn_blocking(move || {
            calls
                .into_iter()
                .map(|call| {
                    let Some(policy) = state.policy(&call) else {
                        // The plugin's author has no other sign of it.
                        tracing::warn!(
                            plugin = call.plugin_id.as_str(),
                            tool = %call.tool,
                            "a call to a tool with no policy is refused"
                        );
                        return assess::undescribed(call);
                    };
                    assess::assess(
                        call,
                        &policy,
                        lang,
                        &state.rules,
                        &assess::Folders {
                            data: &data_dir,
                            models: &models_dir,
                            installation: &installation,
                            forbidden: &state.folders.forbidden,
                            protected: &state.folders.protected,
                            startup: &startup,
                            filled_deletion: state.settings.folder_deletion,
                        },
                        resolver.as_ref(),
                        &known,
                    )
                })
                .collect()
        })
        .await
        .unwrap_or_else(|err| {
            tracing::error!(error = %err, "the assessment of a step panicked");
            Vec::new()
        })
    }

    /// Adds the « always allow » rules of the calls the user allowed;
    /// `true` when there is a new one to record.
    fn always_allow(&self, calls: &[&ToolCall]) -> bool {
        let added = self
            .change(|state| {
                let mut added: Vec<PermissionRule> = Vec::new();
                for rule in calls.iter().filter_map(|call| always::always_allow(call)) {
                    if !state.settings.rules.contains(&rule) && !added.contains(&rule) {
                        added.push(rule);
                    }
                }
                if added.is_empty() {
                    return Ok(false);
                }
                for rule in added {
                    // A call whose tool is no tool's name: logged, and the
                    // answer counts once.
                    match state.rules.push(rule.clone()) {
                        Ok(()) => state.settings.rules.push(rule),
                        Err(err) => {
                            tracing::error!(error = %err, "an always allow rule was refused");
                        }
                    }
                }
                state.settings.revision = state.settings.revision.wrapping_add(1);
                Ok::<_, Infallible>(true)
            })
            .unwrap_or_else(|never| match never {});
        if added {
            self.notify_changed();
        }
        added
    }

    /// Records the settings, off the async threads and outside the state's
    /// lock (`PermissionStore` is blocking file I/O). On failure they still
    /// apply until Jarvis stops, and a notice says they were not saved.
    async fn record(&self) {
        let _one_at_a_time = self.inner.saving.lock().await;
        let settings = self.inner.state.load().settings.clone();
        let store = Arc::clone(&self.inner.store);
        let error = match tokio::task::spawn_blocking(move || store.save(&settings)).await {
            Ok(Ok(())) => return,
            Ok(Err(err)) => err.to_string(),
            Err(err) => err.to_string(),
        };
        tracing::warn!(%error, "permission settings not saved");
        self.inner.bus.notify(
            NoticeLevel::Warning,
            not_saved(self.inner.bus.language()),
            Delivery::Shown,
        );
    }
}

/// What the user reads when the permission settings could not be saved.
fn not_saved(lang: Lang) -> String {
    messages::permissions_not_saved(lang)
}

impl PermissionGate {
    /// The verdict of each call of a plan, given the card's answer (`None`:
    /// no card was needed). « Non » refuses them all; with « oui », the
    /// rejected calls are refused and the others run. « Toujours » also adds
    /// and records the rules of the calls it allowed.
    async fn verdicts(&self, calls: Vec<PlannedCall>, answer: Option<&Answer>) -> Vec<Reviewed> {
        let refused = |call: &ToolCall| {
            answer.is_some_and(|answer| {
                answer.decision == UserDecision::Deny || answer.rejected.contains(&call.id)
            })
        };
        if answer.is_some_and(|answer| answer.decision == UserDecision::AlwaysAllow) {
            // A call in a protected folder runs this time only: lasting
            // access is taken off the list in the settings (ADR-0240). A
            // sensitive setting is asked each time too.
            let allowed: Vec<&ToolCall> = calls
                .iter()
                .filter(|call| {
                    call.needs_validation && !call.this_time_only() && !refused(&call.call)
                })
                .map(|call| &call.call)
                .collect();
            if self.always_allow(&allowed) {
                self.record().await;
            }
        }
        // The user may have turned the switch off while the card was open.
        let turned_off = !self.inner.state.load().settings.folder_deletion;
        calls
            .into_iter()
            .map(|call| {
                let verdict = if refused(&call.call) {
                    Verdict::UserRefused
                } else if turned_off && content::is_named(&call.call) {
                    Verdict::Refuse {
                        reason: "the user turned off the deletion of a folder with its content \
                                 before answering. Nothing was deleted"
                            .to_owned(),
                    }
                } else {
                    Verdict::Allow
                };
                Reviewed {
                    call: call.call,
                    verdict,
                }
            })
            .collect()
    }
}

impl Cards for PermissionGate {
    fn decide_open(
        &self,
        turn_id: &TurnId,
        decision: UserDecision,
        heard: &[PlanId],
    ) -> SpokenAnswer {
        self.inner.open.decide_spoken(turn_id, decision, heard)
    }

    /// A HUD that reloads shows these cards again.
    fn pending(&self) -> Vec<PermissionRequest> {
        self.inner.open.pending()
    }

    fn close_turn(&self, turn_id: &TurnId) {
        self.inner.open.close_turn(turn_id);
    }
}
