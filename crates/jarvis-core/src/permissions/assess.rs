//! One tool call, assessed alone (spec §6.6): its paths canonicalized and
//! checked against Jarvis's data and installation folders, refused, and the protected folders,
//! asked (rule 1, ADR-0028, ADR-0054), the rules applied, and whether the user
//! validates it, given its tool's permission (ADR-0084). Nothing here waits or
//! publishes.

use std::path::Path;

use jarvis_protocol::{
    AlwaysOffer, Decision, Lang, PermissionReason, PlannedCall, ToolCall, ToolEffect, ToolRules,
};
use serde_json::Value;

use super::content;
use super::ports::{PathLookup, PathResolver};
use super::rules::Rules;
use crate::account_tool;
use crate::connections_tool;
use crate::memory_tool;
use crate::plugins_tool;
use crate::quiet_tool;
use crate::settings_tool;

mod case_change;
mod folders;
mod policy;
mod shown;
mod summary;

use crate::messages;
use folders::Place;
pub(super) use folders::{FolderKey, Folders};
pub(super) use policy::{core_policy, is_core};
use shown::shown;
pub(super) use summary::brief;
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
    /// It never runs: it deletes a folder that is not empty, and the user has
    /// not turned that on. The settings open on the switch (ADR-0130).
    FolderDeletionOff(ToolCall),
}

/// Why a path at `place` is refused with no question, `None` when it is not.
fn refusal(place: Place, canonical: &str) -> Option<String> {
    match place {
        // Jarvis's own settings, models (ADR-0128), installation (ADR-0077)
        // and user-forbidden folders: refused with no question, as is a
        // change to a folder that holds one of them (ADR-0054).
        Place::Refused { holds: false, name } => Some(format!("{canonical} is in {name}")),
        Place::Refused { holds: true, name } => Some(format!("{canonical} holds {name}")),
        Place::Protected | Place::HoldsProtected | Place::Elsewhere => None,
    }
}

/// What rule 1 finds of a call's paths.
struct Judged<'a> {
    /// Each path argument's pointer, and its canonical path.
    canonical: Vec<(&'a String, String)>,
    /// A path is in a protected folder, or takes one along.
    in_protected: bool,
    /// The protected folders a path takes along or could return, for the
    /// card.
    held: Vec<String>,
    /// The call deletes a folder that is not empty.
    filled: bool,
}

/// Built-in folder-opening tool: declared as a change so it stays announced
/// and keeps its receipt, while opening an existing folder resolves a
/// dictated folder name like a read (ADR-0092).
const SYSTEM_PLUGIN: &str = "jarvis.system";
const OPEN_FOLDER_TOOL: &str = "system.open_folder";

/// How the gate resolves a path argument of `call` under `policy`. Reading
/// tools and `system.open_folder` may resolve a dictated folder name to the
/// single directory heard the same; any tool that changes files stays exact
/// so an approximate match never redirects a write, move, rename or deletion.
fn path_lookup(call: &ToolCall, policy: &ToolRules) -> PathLookup {
    match policy.effect {
        ToolEffect::Reads { .. } | ToolEffect::ReadsShallow { .. } | ToolEffect::ChangesNothing => {
            PathLookup::SpokenFolders
        }
        ToolEffect::Changes { .. }
            if call.plugin_id.as_str() == SYSTEM_PLUGIN && call.tool == OPEN_FOLDER_TOOL =>
        {
            PathLookup::SpokenFolders
        }
        ToolEffect::Changes { .. } => PathLookup::Exact,
    }
}

/// Rule 1: judges the paths of `call` under `policy`. Blocking: it resolves them on
/// the file system.
///
/// # Errors
///
/// Why the call is refused with no question, for the model.
fn judge_paths<'a>(
    call: &ToolCall,
    policy: &'a ToolRules,
    folders: &Folders<'_>,
    resolver: &dyn PathResolver,
) -> Result<Judged<'a>, String> {
    // On the canonical paths, which are also what the tool gets.
    let mut canonical_paths = Vec::with_capacity(policy.paths.len());
    let mut in_protected = false;
    // The protected folders a path takes along or could return, for the card.
    let mut held: Vec<String> = Vec::new();
    // A tool that reads is judged as a change on a parent folder unless it
    // says it stays at the folder's own level: one that walks the tree
    // could return what a guarded folder holds (ADR-0054).
    let changes = !policy.effect.shallow();
    let lookup = path_lookup(call, policy);
    for pointer in &policy.paths {
        // A path the gate did not see is never allowed: a tool could fall
        // back on a folder of its own choice, protected or not.
        let Some(value) = call.arguments.pointer(pointer) else {
            return Err(format!("the path argument {pointer} is missing"));
        };
        let Some(path) = value.as_str() else {
            return Err(format!("the argument {pointer} is not a path"));
        };
        let canonical = resolver
            .canonicalize(path, lookup)
            .map_err(|err| format!("cannot resolve the path {path:?}: {err}"))?;
        let place = folders.place(Path::new(&canonical), changes);
        if let Some(reason) = refusal(place, &canonical) {
            return Err(reason);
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
            Place::Refused { .. } | Place::Elsewhere => {}
        }
        canonical_paths.push((pointer, canonical));
    }
    let filled = takes_content(call, policy, resolver)?;
    Ok(Judged {
        canonical: canonical_paths,
        in_protected,
        held,
        filled,
    })
}

/// Assesses `call` under `policy`, the `rules` and the `folders`, its
/// summary in `lang`. Blocking: it resolves paths on the file system.
pub(super) fn assess(
    mut call: ToolCall,
    policy: &ToolRules,
    lang: Lang,
    rules: &Rules,
    folders: &Folders<'_>,
    resolver: &dyn PathResolver,
) -> Assessed {
    // The label comes from the tool's declaration alone, refused calls
    // included.
    call.label.clone_from(&policy.label);
    let Judged {
        mut canonical,
        in_protected,
        held,
        filled,
    } = match judge_paths(&call, policy, folders, resolver) {
        Ok(judged) => judged,
        Err(reason) => return refused(call, reason),
    };
    // Before the rewrite, while the arguments still read as the call wrote them.
    case_change::keep_new_case(&call.arguments, &mut canonical);
    for (pointer, canonical) in canonical {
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

    let effect = rules.effect(&call);
    if effect == Some(Decision::Deny) {
        return refused(call, "a permission rule refuses it".to_owned());
    }
    // Not a question while the user has not turned it on: Jarvis shows them
    // the switch instead (ADR-0130).
    if filled && !folders.filled_deletion {
        call.decision = Some(Decision::Deny);
        return Assessed::FolderDeletionOff(call);
    }
    // What the user approves is what the tool may do.
    content::write(&mut call, policy, filled);
    if filled {
        call.label = Some(content::label());
    }
    let confirm = confirm_reason(&call, policy);
    // A protected folder, a sensitive setting, a folder deleted with its
    // content or a one-shot off-computer action is asked whatever a rule
    // allows. Keeping a one-shot off-computer reason (such as `WriteFormula`)
    // over `ProtectedFolder` preserves `stays_on_the_computer() == false` so
    // a spoken « oui » stays refused after untrusted text (ADR-0106).
    let remote = confirm.is_some_and(|r| r.this_time_only() && !r.stays_on_the_computer());
    let reason = if remote {
        confirm
    } else if in_protected {
        Some(PermissionReason::ProtectedFolder)
    } else if sensitive {
        Some(PermissionReason::SensitiveSetting)
    } else if filled {
        Some(PermissionReason::DeleteFolder)
    } else {
        confirm
    };
    // The tool's permission (ADR-0084): « Demander » set by the user asks,
    // « Toujours » runs, and with neither
    // the tool keeps its default: it asks when it has a reason to.
    let asked_by_rule = effect == Some(Decision::Ask);
    let needs_validation = reason.is_some_and(PermissionReason::this_time_only)
        || match effect {
            Some(Decision::Ask) => true,
            Some(Decision::Allow) => false,
            Some(Decision::Deny) | None => reason.is_some(),
        };
    let (summary, said) = sentences(lang, &call, policy, filled, &held);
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
            read_only: policy.effect.reads_only(),
            reason,
            needs_validation,
            value: shown.value,
            folder: shown.folder,
            always: shown.always,
            connection: None,
        },
        said,
    )
}

/// Whether `call` deletes, by the reason of its `policy`, a folder that is
/// not empty. Blocking: it reads the folder.
///
/// # Errors
///
/// Why, for the model, when a folder cannot be read or is reached by a link.
fn takes_content(
    call: &ToolCall,
    policy: &ToolRules,
    resolver: &dyn PathResolver,
) -> Result<bool, String> {
    if !confirm_reason(call, policy).is_some_and(PermissionReason::deletes) {
        return Ok(false);
    }
    // `judge_paths` refused a path that is missing or is no text.
    let sent = policy
        .paths
        .iter()
        .filter_map(|pointer| call.arguments.pointer(pointer)?.as_str());
    for path in sent {
        if resolver
            .holds_entries(path)
            .map_err(|err| format!("cannot read what {path:?} holds: {err}"))?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The step as the card shows it, then as Jarvis says it, both in `lang`.
/// `filled`: it deletes a folder with its content, which both say. The card
/// adds that the bin may not keep it; aloud, `announcement` says so.
fn sentences(
    lang: Lang,
    call: &ToolCall,
    policy: &ToolRules,
    filled: bool,
    held: &[String],
) -> (String, String) {
    let whole = |step: String| {
        if filled {
            messages::with_content(lang, &step)
        } else {
            step
        }
    };
    let summary = policy.summary.as_ref().map_or_else(
        || call.tool.clone(),
        |template| fill(template.get(lang), &call.arguments),
    );
    let mut summary = with_held(lang, whole(summary), held);
    if filled {
        summary.push_str(&messages::lost_without_bin(lang));
    }
    (
        summary,
        said_with_held(lang, whole(said(lang, policy, &call.arguments)), held),
    )
}

/// The step as Jarvis says it in `lang`: its template filled with each
/// path's name, else the tool's label, else words.
fn said(lang: Lang, policy: &ToolRules, arguments: &Value) -> String {
    policy.summary.as_ref().map_or_else(
        || {
            policy.label.as_ref().map_or_else(
                || messages::use_a_tool(lang),
                |label| label.get(lang).to_owned(),
            )
        },
        |template| spoken(template.get(lang), arguments, &policy.paths),
    )
}

/// `said`, then the protected folders the call takes along or could return,
/// in `lang`, each by its name.
fn said_with_held(lang: Lang, said: String, held: &[String]) -> String {
    let names: Vec<&str> = held.iter().map(|folder| last_name(folder)).collect();
    match names.as_slice() {
        [] => said,
        [one] => messages::said_holds_one(lang, &said, one),
        several => messages::said_holds_several(lang, &said, &several.join(", ")),
    }
}

/// `summary`, then the protected folders the call takes along or could
/// return, in `lang`, so the user sees what goes with a parent folder
/// (ADR-0054).
fn with_held(lang: Lang, summary: String, held: &[String]) -> String {
    match held {
        [] => summary,
        [one] => messages::summary_holds_one(lang, &summary, one),
        several => messages::summary_holds_several(lang, &summary, &several.join(", ")),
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
fn confirm_reason(call: &ToolCall, policy: &ToolRules) -> Option<PermissionReason> {
    let confirmation = policy.effect.confirmation()?;
    let reason = confirmation.reason;
    let Some(pointer) = &confirmation.when else {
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
/// `plugins.enable`, `listen.pause`, `turn.stop`, `connections.find` and
/// `connections.add` check their own; any other call passes.
fn check_core_arguments(call: &ToolCall) -> Result<(), String> {
    memory_tool::check(call)
        .and_then(|()| plugins_tool::check(call))
        .and_then(|()| quiet_tool::check(call))
        .and_then(|()| connections_tool::check(call))
        .and_then(|()| account_tool::check(call))
}

#[cfg(test)]
mod tests;
