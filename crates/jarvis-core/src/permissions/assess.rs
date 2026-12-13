//! One tool call, assessed alone (spec §6.6): its paths canonicalized and
//! checked against Jarvis's data and installation folders, refused, and the protected folders,
//! asked (rule 1, ADR-0028, ADR-0054), the rules applied, and whether the user
//! validates it, given the validation mode (rule 2, ADR-0010). Nothing here
//! waits or publishes.

use std::path::Path;

use jarvis_protocol::{
    AlwaysOffer, Decision, Lang, PermissionReason, PlannedCall, ToolCall, ToolPolicy,
    ValidationMode,
};
use serde_json::Value;

use super::ports::PathResolver;
use super::rules::Rules;
use crate::memory_tool;
use crate::plugins_tool;
use crate::settings_tool;

mod folders;
mod policy;
mod shown;
mod summary;

use folders::Place;
pub(super) use folders::{FolderKey, Folders};
pub(super) use policy::{core_policy, is_core};
use shown::shown;
use summary::{fill, last_name, spoken};

/// A call assessed: what the plan shows of it, or why it is refused.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Assessed {
    /// It may run, after the user's validation when `needs_validation`; with
    /// the step as Jarvis says it.
    Planned(PlannedCall, String),
    /// It never runs: Jarvis's data or installation folder, a folder the
    /// user forbids, a rule, a bad path.
    Refused {
        /// The call, as the model sent it.
        call: ToolCall,
        /// Why, for the model.
        reason: String,
    },
}

/// Why a path at `place` is refused with no question, `None` when it is not.
fn refusal(place: Place, canonical: &str) -> Option<String> {
    match place {
        // Jarvis's own settings: a « oui » obtained by a text the model read
        // would let it rewrite its own permissions.
        Place::Data => Some(format!("{canonical} is in Jarvis's data folder")),
        // Its programs and the manifests read at the next start: a write
        // there changes what runs without a card (ADR-0077).
        Place::Installation => Some(format!("{canonical} is in Jarvis's installation folder")),
        // The user's own choice, made in the settings: no question.
        Place::Forbidden => Some(format!("{canonical} is in a folder the user forbids")),
        // Deleting or moving the folder takes what it holds along.
        Place::HoldsData => Some(format!("{canonical} holds Jarvis's data folder")),
        Place::HoldsInstallation => Some(format!("{canonical} holds Jarvis's installation folder")),
        Place::HoldsForbidden => Some(format!("{canonical} holds a folder the user forbids")),
        Place::Protected | Place::HoldsProtected | Place::Elsewhere => None,
    }
}

/// Assesses `call` under `policy`, the validation `mode`, the `rules` and
/// the `folders`, its summary in `lang`. Blocking: it resolves paths on the
/// file system.
pub(super) fn assess(
    mut call: ToolCall,
    policy: &ToolPolicy,
    lang: Lang,
    mode: ValidationMode,
    rules: &Rules,
    folders: &Folders<'_>,
    resolver: &dyn PathResolver,
) -> Assessed {
    // The label comes from the tool's declaration alone, refused calls
    // included.
    call.label.clone_from(&policy.label);
    // Rule 1, on the canonical paths, which are also what the tool gets.
    let mut canonical_paths = Vec::with_capacity(policy.paths.len());
    let mut in_protected = false;
    // The protected folders a path takes along or could return, for the card.
    let mut held: Vec<String> = Vec::new();
    // A tool that reads is judged as a change on a parent folder unless it
    // says it stays at the folder's own level: one that walks the tree
    // could return what a guarded folder holds (ADR-0054).
    let changes = !(policy.read_only && policy.shallow);
    for pointer in &policy.paths {
        // A path the gate did not see is never allowed: a tool could fall
        // back on a folder of its own choice, protected or not.
        let Some(value) = call.arguments.pointer(pointer) else {
            return refused(call, format!("the path argument {pointer} is missing"));
        };
        let Some(path) = value.as_str() else {
            return refused(call, format!("the argument {pointer} is not a path"));
        };
        let canonical = match resolver.canonicalize(path) {
            Ok(canonical) => canonical,
            Err(err) => {
                let reason = format!("cannot resolve the path {path:?}: {err}");
                return refused(call, reason);
            }
        };
        let place = folders.place(Path::new(&canonical), changes);
        if let Some(reason) = refusal(place, &canonical) {
            return refused(call, reason);
        }
        match place {
            Place::Protected => in_protected = true,
            Place::HoldsProtected => {
                in_protected = true;
                for folder in folders.held_protected(Path::new(&canonical)) {
                    if !held.iter().any(|known| known == folder) {
                        held.push(folder.to_owned());
                    }
                }
            }
            Place::Data
            | Place::Installation
            | Place::Forbidden
            | Place::HoldsData
            | Place::HoldsInstallation
            | Place::HoldsForbidden
            | Place::Elsewhere => {}
        }
        canonical_paths.push((pointer, canonical));
    }
    for (pointer, canonical) in canonical_paths {
        if let Some(value) = call.arguments.pointer_mut(pointer) {
            *value = Value::String(canonical);
        }
    }

    // A setting the model may not change, or a value that is not one, is
    // refused with no question: no « oui » can widen what the model may do.
    let sensitive = match settings_tool::needs_card(&call) {
        Ok(sensitive) => sensitive,
        Err(reason) => return refused(call, reason),
    };
    // A preference the model may not remember (blank, too long, an unknown
    // field) is refused with no question, like a setting it may not change.
    if let Err(reason) = check_core_arguments(&call) {
        return refused(call, reason);
    }

    let effect = rules.effect(&call, policy);
    if effect == Some(Decision::Deny) {
        return refused(call, "a permission rule refuses it".to_owned());
    }
    // A protected folder, a sensitive setting or a mail sent is asked in
    // every mode, whatever a rule allows.
    let reason = if in_protected {
        Some(PermissionReason::ProtectedFolder)
    } else if sensitive {
        Some(PermissionReason::SensitiveSetting)
    } else {
        confirm_reason(&call, policy)
    };
    // « Demander », set by the user on the whole tool, asks in every mode
    // (ADR-0084).
    let asked_by_rule = effect == Some(Decision::Ask);
    let needs_validation = reason.is_some_and(PermissionReason::this_time_only)
        || asked_by_rule
        || effect != Some(Decision::Allow) && mode_asks(mode, policy, reason);
    let (summary, said) = sentences(lang, &call, policy, &held);
    call.summary = Some(summary.clone());
    call.decision = Some(if needs_validation {
        Decision::Ask
    } else {
        Decision::Allow
    });
    let mut shown = shown(&call, policy, needs_validation, reason);
    // The rule « always » would add counts for nothing beside the user's
    // « Demander ».
    if asked_by_rule {
        shown.always = AlwaysOffer::Never;
    }
    Assessed::Planned(
        PlannedCall {
            call,
            summary,
            read_only: policy.read_only,
            reason,
            needs_validation,
            value: shown.value,
            folder: shown.folder,
            always: shown.always,
        },
        said,
    )
}

/// Whether `mode` alone asks before a call of the tool of `policy`, for the
/// reason `reason` (rule 2, ADR-0010).
fn mode_asks(mode: ValidationMode, policy: &ToolPolicy, reason: Option<PermissionReason>) -> bool {
    match mode {
        ValidationMode::Off => false,
        ValidationMode::Sensitive => reason.is_some(),
        ValidationMode::Actions => reason.is_some() || !policy.read_only,
        ValidationMode::All => true,
    }
}

/// The step as the card shows it, then as Jarvis says it, both in `lang`.
fn sentences(
    lang: Lang,
    call: &ToolCall,
    policy: &ToolPolicy,
    held: &[String],
) -> (String, String) {
    let summary = policy.summary.as_ref().map_or_else(
        || call.tool.clone(),
        |template| fill(template.get(lang), &call.arguments),
    );
    (
        with_held(lang, summary, held),
        said(lang, policy, &call.arguments, held),
    )
}

/// The step as Jarvis says it in `lang`: its template filled with each
/// path's name, else the tool's label, else words; then the protected
/// folders it takes along, each by its name.
fn said(lang: Lang, policy: &ToolPolicy, arguments: &Value, held: &[String]) -> String {
    let said = policy.summary.as_ref().map_or_else(
        || {
            policy.label.as_ref().map_or_else(
                || match lang {
                    Lang::Fr => "Utiliser un outil".to_owned(),
                    Lang::En => "Use a tool".to_owned(),
                },
                |label| match lang {
                    Lang::Fr => label.fr.clone(),
                    Lang::En => label.en.clone(),
                },
            )
        },
        |template| spoken(template.get(lang), arguments, &policy.paths),
    );
    let names: Vec<&str> = held.iter().map(|folder| last_name(folder)).collect();
    match (names.as_slice(), lang) {
        ([], _) => said,
        ([one], Lang::Fr) => format!("{said}, qui contient le dossier protégé {one}"),
        ([one], Lang::En) => format!("{said}, which holds the protected folder {one}"),
        (several, Lang::Fr) => format!(
            "{said}, qui contient les dossiers protégés {}",
            several.join(", ")
        ),
        (several, Lang::En) => format!(
            "{said}, which holds the protected folders {}",
            several.join(", ")
        ),
    }
}

/// `summary`, then the protected folders the call takes along or could
/// return, in `lang`, so the user sees what goes with a parent folder
/// (ADR-0054).
fn with_held(lang: Lang, summary: String, held: &[String]) -> String {
    match (held, lang) {
        ([], _) => summary,
        ([one], Lang::Fr) => format!("{summary} (contient le dossier protégé {one})"),
        ([one], Lang::En) => format!("{summary} (holds the protected folder {one})"),
        (several, Lang::Fr) => format!(
            "{summary} (contient les dossiers protégés {})",
            several.join(", ")
        ),
        (several, Lang::En) => format!(
            "{summary} (holds the protected folders {})",
            several.join(", ")
        ),
    }
}

/// A tool its plugin's manifest does not describe is refused with no
/// question (ADR-0053): the gate knows neither what it does nor which of its
/// arguments are paths, so a « oui » could open Jarvis's data folder.
pub(super) fn undescribed(call: ToolCall) -> Assessed {
    // Also a plugin disabled during the turn: its policies are gone.
    let reason = "its plugin is not enabled, or its manifest does not describe it";
    refused(call, reason.to_owned())
}

fn refused(mut call: ToolCall, reason: String) -> Assessed {
    call.decision = Some(Decision::Deny);
    Assessed::Refused { call, reason }
}

/// The tool's reason to confirm, when its `confirmWhen` argument, if it has
/// one, is present and not empty (an event with attendees invites people).
fn confirm_reason(call: &ToolCall, policy: &ToolPolicy) -> Option<PermissionReason> {
    let reason = policy.confirm?;
    let Some(pointer) = &policy.confirm_when else {
        return Some(reason);
    };
    let present = match call.arguments.pointer(pointer) {
        None | Some(Value::Null) => false,
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(fields)) => !fields.is_empty(),
        Some(_) => true,
    };
    present.then_some(reason)
}

/// Whether the arguments of a core step can be read: `memory.remember`,
/// and `plugins.enable` check their own; any other call passes.
fn check_core_arguments(call: &ToolCall) -> Result<(), String> {
    memory_tool::check(call).and_then(|()| plugins_tool::check(call))
}

#[cfg(test)]
mod tests;
