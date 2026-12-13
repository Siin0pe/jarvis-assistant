//! [`PermissionGate`]: every tool call goes through it (spec §6.6, ADR-0007,
//! ADR-0010, ADR-0028). It refuses a path in Jarvis's data or installation
//! folder (ADR-0077), asks for one in a protected folder, announces the plan
//! of a step (`tool.plan`), asks « Je continue ? » on a card when a call
//! needs the user's validation (`permission.request`), and waits for
//! `permission.decide`. A refusal, or
//! no answer before the turn ends, runs nothing.

mod always;
mod assess;
mod card;
mod own;
mod ports;
mod rules;
mod settings_card;
mod spoken;
mod state;
#[cfg(test)]
mod test_support;
mod untrusted;

use std::collections::HashMap;
use std::convert::Infallible;
use std::path::Path;
use std::sync::Arc;

use arc_swap::ArcSwap;
use async_trait::async_trait;
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Event, Lang, NoticeLevel, PermissionReason,
    PermissionRequest, PermissionSettings, PermissionStore, PlanId, PlannedCall, PluginId,
    ToolCall, ToolCallId, ToolPlan, ToolPolicy, TurnId, UserDecision,
};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::agent::{PlanFacts, PlanGate, Reviewed, Verdict};
use crate::events::{Delivery, EventBus};
use crate::orchestrator::{Cards, SpokenAnswer};
use assess::Assessed;
use card::{Answer, OpenCards};
pub use own::OwnFolders;
pub use ports::PathResolver;
use rules::Rules;
use spoken::announcement;
use state::{FolderKeys, State};

/// Why calls of a refused card do not run, as the model reads it.
const USER_REFUSED: &str = "the user refused";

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
    resolver: Arc<dyn PathResolver>,
    store: Arc<dyn PermissionStore>,
    /// The Jarvis data folder, canonical: a path in it is refused, whatever
    /// the settings say and the user answers (ADR-0028).
    data_dir: Arc<assess::FolderKey>,
    /// The installation's folders, canonical: refused like the data folder
    /// (ADR-0077).
    installation: Arc<[assess::FolderKey]>,
    /// The same folder as the user reads it, for `permission.settings`.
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
    /// Language of the gate's notices: the answers' language (EF-03).
    language: Lang,
}

impl PermissionGate {
    /// A gate applying `settings`, read at start from `permissions.toml`
    /// (or the defaults), recording changes through `store`. A path in one
    /// of Jarvis's `own` folders, its data or its installation, is refused
    /// whatever the settings say. Its notices are in `language`.
    ///
    /// # Errors
    ///
    /// When a protected folder or one of Jarvis's own folders cannot be
    /// resolved, or a rule is refused (`InvalidData`: it could never match,
    /// names no tool, asks, or is not a valid glob): Jarvis cannot read its
    /// settings.
    pub fn new(
        bus: EventBus,
        resolver: Arc<dyn PathResolver>,
        store: Arc<dyn PermissionStore>,
        own: OwnFolders<'_>,
        settings: PermissionSettings,
        language: Lang,
    ) -> std::io::Result<Self> {
        let data_folder = resolver.canonicalize(own.data)?;
        let data_dir = Arc::new(assess::FolderKey::new(Path::new(&data_folder)));
        // An installation folder that cannot be resolved stops the start, as
        // the data folder does: a gate that guards less is not started.
        let installation = own
            .installation
            .iter()
            .map(|folder| {
                resolver
                    .canonicalize(folder)
                    .map(|canonical| assess::FolderKey::new(Path::new(&canonical)))
            })
            .collect::<std::io::Result<Arc<[_]>>>()?;
        let folders = FolderKeys::of(resolver.as_ref(), &settings)?;
        let rules = Rules::compile(&settings.rules)
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
        Ok(Self {
            inner: Arc::new(Inner {
                bus,
                resolver,
                store,
                data_dir,
                installation,
                data_folder,
                state: ArcSwap::from_pointee(State {
                    settings,
                    rules,
                    folders,
                    policies: HashMap::new(),
                }),
                changing: Mutex::new(()),
                open: OpenCards::default(),
                saving: tokio::sync::Mutex::new(()),
                language,
            }),
        })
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
    /// patterns are compiled and the folders resolved first, off the async
    /// threads and outside the lock; the revision is then checked and the
    /// settings applied at once, under it.
    async fn update(&self, settings: PermissionSettings) -> Result<(), CommandError> {
        let invalid = |reason: String| CommandError::InvalidArgument { reason };
        let rules = Rules::compile(&settings.rules).map_err(invalid)?;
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
            for rule in &settings.rules {
                let policy = state
                    .policies
                    .iter()
                    .find(|((_, tool), _)| *tool == rule.tool)
                    .map(|(_, policy)| policy);
                rule.check(policy).map_err(|err| invalid(err.to_string()))?;
            }
            state.settings = PermissionSettings {
                revision: current.wrapping_add(1),
                ..settings
            };
            state.rules = rules;
            state.folders = folders;
            Ok(())
        })?;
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

    /// Assesses each call of a step on a blocking thread, on a snapshot of
    /// the state: resolving paths reads the file system, and no lock is held
    /// meanwhile. If that thread panics, nothing is reviewed, so nothing
    /// runs.
    async fn assess(&self, calls: Vec<ToolCall>, lang: Lang) -> Vec<Assessed> {
        let state = self.inner.state.load_full();
        let resolver = Arc::clone(&self.inner.resolver);
        let data_dir = Arc::clone(&self.inner.data_dir);
        let installation = Arc::clone(&self.inner.installation);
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
                        state.settings.validation,
                        &state.rules,
                        &assess::Folders {
                            data: &data_dir,
                            installation: &installation,
                            forbidden: &state.folders.forbidden,
                            protected: &state.folders.protected,
                        },
                        resolver.as_ref(),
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
        self.change(|state| {
            let added: Vec<_> = calls
                .iter()
                .filter_map(|call| always::always_allow(call, state.policy(call).as_deref()?))
                .filter(|rule| !state.settings.rules.contains(rule))
                .collect();
            if added.is_empty() {
                return Ok(false);
            }
            for rule in added {
                // An escaped value is always a valid glob; a failure is
                // logged and the answer counts once.
                match state.rules.push(rule.clone()) {
                    Ok(()) => state.settings.rules.push(rule),
                    Err(err) => {
                        tracing::error!(error = %err, "an always allow rule did not compile");
                    }
                }
            }
            state.settings.revision = state.settings.revision.wrapping_add(1);
            Ok::<_, Infallible>(true)
        })
        .unwrap_or_else(|never| match never {})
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
            not_saved(self.inner.language).to_owned(),
            Delivery::Shown,
        );
    }
}

/// What the user reads when the permission settings could not be saved.
fn not_saved(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => {
            "Je n'ai pas pu enregistrer les autorisations : elles valent jusqu'à la fermeture de Jarvis."
        }
        Lang::En => "I could not save the permissions: they apply until Jarvis closes.",
    }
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
            // access is taken off the list in the settings (ADR-0028). A
            // sensitive setting is asked each time too (JAR-192).
            let allowed: Vec<&ToolCall> = calls
                .iter()
                .filter(|call| {
                    call.needs_validation
                        && !call.reason.is_some_and(PermissionReason::this_time_only)
                        && !refused(&call.call)
                })
                .map(|call| &call.call)
                .collect();
            if self.always_allow(&allowed) {
                self.record().await;
            }
        }
        calls
            .into_iter()
            .map(|call| {
                let verdict = if refused(&call.call) {
                    Verdict::Refuse {
                        reason: USER_REFUSED.to_owned(),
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
    fn decide_open(&self, turn_id: &TurnId, decision: UserDecision) -> SpokenAnswer {
        self.inner.open.decide_spoken(turn_id, decision)
    }

    /// A HUD that reloads shows these cards again.
    fn pending(&self) -> Vec<PermissionRequest> {
        self.inner.open.pending()
    }
}

#[async_trait]
impl PlanGate for PermissionGate {
    async fn review(
        &self,
        turn_id: &TurnId,
        calls: Vec<ToolCall>,
        facts: &PlanFacts<'_>,
        cancel: &CancellationToken,
    ) -> Vec<Reviewed> {
        let mut reviewed = Vec::with_capacity(calls.len());
        let mut planned = Vec::with_capacity(calls.len());
        // Each planned step as Jarvis says it, in the same order.
        let mut said = Vec::with_capacity(calls.len());
        for assessed in self.assess(calls, facts.lang).await {
            match assessed {
                Assessed::Planned(call, spoken) => {
                    planned.push(call);
                    said.push(spoken);
                }
                Assessed::Refused { call, reason } => reviewed.push(Reviewed {
                    call,
                    verdict: Verdict::Refuse { reason },
                }),
            }
        }
        // A step that follows text from outside asks a card (ADR-0030,
        // JAR-177, JAR-176): the model may be carrying out that text.
        untrusted::ask_core_steps_after_untrusted(&mut planned, facts.untrusted_sources);
        settings_card::word(&mut planned, facts);
        let announced = planned
            .iter()
            .any(|call| !call.read_only || call.needs_validation);
        let to_validate: Vec<ToolCallId> = planned
            .iter()
            .filter(|call| call.needs_validation)
            .map(|call| call.call.id.clone())
            .collect();
        if !announced {
            reviewed.extend(planned.into_iter().map(|call| Reviewed {
                call: call.call,
                verdict: Verdict::Allow,
            }));
            return reviewed;
        }

        let plan = ToolPlan {
            id: PlanId::new(Uuid::now_v7().to_string()),
            announcement: announcement(facts, &planned, &said),
            calls: planned,
            untrusted_sources: facts.untrusted_sources.to_vec(),
        };
        let bus = &self.inner.bus;
        bus.publish(
            Some(turn_id.clone()),
            Event::ToolPlan { plan: plan.clone() },
        );
        let answer = if to_validate.is_empty() {
            None
        } else {
            let Some(answer) = self
                .inner
                .open
                .ask(bus, turn_id, &plan, to_validate, cancel)
                .await
            else {
                reviewed.extend(plan.calls.into_iter().map(|call| Reviewed {
                    call: call.call,
                    verdict: Verdict::Refuse {
                        reason: "the turn ended before the user answered".to_owned(),
                    },
                }));
                return reviewed;
            };
            Some(answer)
        };
        reviewed.extend(self.verdicts(plan.calls, answer.as_ref()).await);
        reviewed
    }

    fn untrusted_output(&self, call: &ToolCall) -> bool {
        self.inner.state.load().untrusted_output(call)
    }

    fn register(&self, plugin_id: &PluginId, tools: &[ToolPolicy]) {
        let Ok(()) = self.change(|state| {
            // Replaces the plugin's tools: one taken off its manifest keeps
            // no policy (ADR-0053).
            state.policies.retain(|(plugin, _), _| plugin != plugin_id);
            for tool in tools {
                state
                    .policies
                    .insert((plugin_id.clone(), tool.name.clone()), tool.clone());
            }
            Ok::<_, Infallible>(())
        });
    }

    fn unregister(&self, plugin_id: &PluginId) {
        let Ok(()) = self.change(|state| {
            state.policies.retain(|(plugin, _), _| plugin != plugin_id);
            Ok::<_, Infallible>(())
        });
    }
}
