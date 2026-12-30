//! What the permission gate judges a tool by, once its manifest is read
//! (ADR-0116). `ToolPolicy` is the manifest's flat text, which a plugin
//! writes and the HUD reads; `ToolRules` is the same tool parsed: a
//! confirmation exists only for a tool that changes something, a wait
//! sentence only for one that only reads, and the argument a confirmation
//! depends on only beside its reason. The gate keeps `ToolRules` alone, so
//! no decision can meet a combination the manifest's check refuses.

use std::collections::HashSet;

use super::access::{MailUse, PathLookup, ToolAccess};
use super::card::{CardField, CardFieldKind};
use super::manifest::ToolPolicy;
use super::manifest_error::{DuplicateKind, ManifestError};
use crate::tool::{Localized, ToolLabel};
use crate::verdict::PermissionReason;

/// A tool as the gate judges it. Its name is the key the gate keeps it
/// under, written there alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolRules {
    /// What the tool does to the data, with what only that kind of tool has.
    pub effect: ToolEffect,
    /// The plan's sentence, in each language (`ToolPolicy::summary`).
    pub summary: Option<Localized>,
    /// The tool's short name, in each language (`ToolPolicy::label`).
    pub label: Option<ToolLabel>,
    /// The arguments that are paths (`ToolPolicy::paths`).
    pub paths: Vec<String>,
    /// How the gate resolves missing folder segments in [`paths`](Self::paths)
    /// (ADR-0092).
    pub path_lookup: PathLookup,
    /// The arguments that name an object a tool gave (`ToolPolicy::ids`).
    pub ids: Vec<String>,
    /// The argument the card shows as the value approved
    /// (`ToolPolicy::always_allow_by`).
    pub always_allow_by: Option<String>,
    /// The argument where the gate writes whether a folder goes with its
    /// content (`ToolPolicy::content_by`).
    pub content_by: Option<String>,
    /// Whether the result holds text from outside
    /// (`ToolPolicy::untrusted_output`).
    pub untrusted_output: bool,
    /// Whether it receives what the user said and may mark a refused call
    /// unrun (`ToolPolicy::hears_request`).
    pub hears_request: bool,
    /// What it does for the user's mails (`ToolPolicy::mail`).
    pub mail: Option<MailUse>,
    /// The attached files it opens, if any (`ToolPolicy::opens`).
    pub opens: Option<FileOpener>,
    /// The fields of the tool's approval card, in order (`ToolPolicy::card`).
    pub card: Vec<CardField>,
}

/// The files a tool opens when the user attaches one (ADR-0126).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileOpener {
    /// The name of the argument that takes the file's path.
    pub argument: String,
    /// The extensions, lowercase and without their dot.
    pub extensions: Vec<String>,
}

/// What a tool does to the data, and what goes with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolEffect {
    /// It only reads, and may walk the tree below its paths.
    Reads {
        /// The sentence said as it starts, when it takes long (ADR-0108).
        slow: Option<Localized>,
    },
    /// It only reads the path it is given and what is directly in it.
    ReadsShallow {
        /// The sentence said as it starts, when it takes long (ADR-0108).
        slow: Option<Localized>,
    },
    /// It changes no data, but is announced like a change (ADR-0063).
    ChangesNothing,
    /// It changes something.
    Changes {
        /// Why it is asked before it runs, if it is (rule 2).
        confirm: Option<ToolConfirmation>,
        /// The sentence the user reads once it has succeeded (ADR-0132).
        receipt: Option<Localized>,
    },
}

/// Why a tool that changes something is asked before it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolConfirmation {
    /// The reason the card gives (ADR-0084).
    pub reason: PermissionReason,
    /// Ask only when this argument is present and not empty, for example
    /// `/attendees` for an event that invites people.
    pub when: Option<String>,
}

impl ToolEffect {
    /// Whether the tool only reads: neither announced nor asked.
    #[must_use]
    pub const fn reads_only(&self) -> bool {
        matches!(self, Self::Reads { .. } | Self::ReadsShallow { .. })
    }

    /// Whether the tool reads one level only.
    #[must_use]
    pub const fn shallow(&self) -> bool {
        matches!(self, Self::ReadsShallow { .. })
    }

    /// The sentence said as a slow read starts.
    #[must_use]
    pub const fn slow(&self) -> Option<&Localized> {
        match self {
            Self::Reads { slow } | Self::ReadsShallow { slow } => slow.as_ref(),
            Self::ChangesNothing | Self::Changes { .. } => None,
        }
    }

    /// Why the tool is asked, when it is.
    #[must_use]
    pub const fn confirmation(&self) -> Option<&ToolConfirmation> {
        match self {
            Self::Changes { confirm, .. } => confirm.as_ref(),
            Self::Reads { .. } | Self::ReadsShallow { .. } | Self::ChangesNothing => None,
        }
    }
}

impl ToolRules {
    /// Whether `policy` parses, without building anything: the manifest's
    /// check reads it borrowed and allocates nothing but an error.
    ///
    /// # Errors
    ///
    /// What disagrees: a reason to confirm on a tool that changes nothing
    /// ([`ManifestError::ReadOnlyConfirm`],
    /// [`ManifestError::ChangesNothingBeside`]), an argument to confirm by
    /// without a reason ([`ManifestError::ConfirmWhenWithoutConfirm`]), a
    /// wait sentence on
    /// a tool announced already ([`ManifestError::SlowAnnounced`]), a receipt
    /// on a tool that changes nothing
    /// ([`ManifestError::ReceiptWithoutChange`]), a `pathLookup` with no
    /// paths or on a confirmed change
    /// ([`ManifestError::PathLookupWithoutPaths`],
    /// [`ManifestError::SpokenFoldersWithConfirm`]), or files opened by a tool
    /// that does more than read one ([`ManifestError::OpensMoreThanAFile`],
    /// [`ManifestError::OpensAsTrusted`], [`ManifestError::BadExtension`]).
    pub fn check(policy: &ToolPolicy) -> Result<(), ManifestError> {
        let name = || policy.name.clone();
        if !policy.card.is_empty() && policy.access.reads_only() {
            return Err(ManifestError::CardOnRead(name()));
        }
        let mut card_fields = HashSet::new();
        for field in &policy.card {
            let one_key = field
                .at
                .strip_prefix('/')
                .is_some_and(|key| !key.is_empty() && !key.contains(['/', '~']));
            if !one_key {
                return Err(ManifestError::BadPointer(field.at.clone()));
            }
            if !card_fields.insert(field.at.as_str()) {
                return Err(ManifestError::Duplicate {
                    kind: DuplicateKind::CardField,
                    name: field.at.clone(),
                });
            }
            if field.kind == CardFieldKind::Text && field.label.is_some() {
                return Err(ManifestError::CardTextWithLabel(name()));
            }
            let needs_label = field.kind != CardFieldKind::Text;
            match &field.label {
                Some(label) => {
                    if label.values().any(|text| text.trim().is_empty()) {
                        return Err(ManifestError::EmptyLabel(name()));
                    }
                }
                None if needs_label => return Err(ManifestError::EmptyLabel(name())),
                None => {}
            }
        }
        if policy.confirm.is_none() && policy.confirm_when.is_some() {
            return Err(ManifestError::ConfirmWhenWithoutConfirm(name()));
        }
        if policy.receipt.is_some() && policy.access != ToolAccess::Changes {
            return Err(ManifestError::ReceiptWithoutChange(name()));
        }
        if policy.path_lookup.is_some() && policy.paths.is_empty() {
            return Err(ManifestError::PathLookupWithoutPaths(name()));
        }
        if policy.path_lookup == Some(PathLookup::SpokenFolders) && policy.confirm.is_some() {
            return Err(ManifestError::SpokenFoldersWithConfirm(name()));
        }
        if !policy.opens.is_empty() {
            if !policy.access.reads_only() || path_argument(&policy.paths).is_none() {
                return Err(ManifestError::OpensMoreThanAFile(name()));
            }
            if !policy.untrusted_output {
                return Err(ManifestError::OpensAsTrusted(name()));
            }
            if let Some(bad) = policy.opens.iter().find(|name| !is_extension(name)) {
                return Err(ManifestError::BadExtension(bad.clone()));
            }
        }
        let (confirm, slow) = (policy.confirm.is_some(), policy.slow.is_some());
        match policy.access {
            ToolAccess::Reads | ToolAccess::ReadsShallow if confirm => {
                Err(ManifestError::ReadOnlyConfirm(name()))
            }
            ToolAccess::ChangesNothing | ToolAccess::Changes if slow => {
                Err(ManifestError::SlowAnnounced(name()))
            }
            ToolAccess::ChangesNothing if confirm => {
                Err(ManifestError::ChangesNothingBeside(name()))
            }
            ToolAccess::Reads
            | ToolAccess::ReadsShallow
            | ToolAccess::ChangesNothing
            | ToolAccess::Changes => Ok(()),
        }
    }
}

/// The one argument that is a path, when `paths` points to one and it is not
/// inside another.
fn path_argument(paths: &[String]) -> Option<&str> {
    let [pointer] = paths else { return None };
    let name = pointer.strip_prefix('/')?;
    // `~` escapes a character of a pointer: no argument of ours has one.
    (!name.is_empty() && !name.contains(['/', '~'])).then_some(name)
}

/// Whether `name` is an extension as `opens` writes one.
fn is_extension(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
}

impl TryFrom<ToolPolicy> for ToolRules {
    type Error = ManifestError;

    /// The tool parsed, its fields moved, not copied.
    ///
    /// # Errors
    ///
    /// As [`ToolRules::check`].
    fn try_from(policy: ToolPolicy) -> Result<Self, Self::Error> {
        Self::check(&policy)?;
        // The name is the gate's key, kept there alone.
        let ToolPolicy {
            name: _,
            confirm,
            confirm_when,
            access,
            summary,
            receipt,
            label,
            paths,
            path_lookup,
            ids,
            always_allow_by,
            content_by,
            untrusted_output,
            hears_request,
            mail,
            opens,
            slow,
            suggestion: _,
            card,
        } = policy;
        let opens = path_argument(&paths)
            .filter(|_| !opens.is_empty())
            .map(|argument| FileOpener {
                argument: argument.to_owned(),
                extensions: opens,
            });
        let path_lookup = path_lookup.unwrap_or(match access {
            ToolAccess::Reads | ToolAccess::ReadsShallow | ToolAccess::ChangesNothing => {
                PathLookup::SpokenFolders
            }
            ToolAccess::Changes => PathLookup::Exact,
        });
        let effect = match access {
            ToolAccess::Reads => ToolEffect::Reads { slow },
            ToolAccess::ReadsShallow => ToolEffect::ReadsShallow { slow },
            ToolAccess::ChangesNothing => ToolEffect::ChangesNothing,
            ToolAccess::Changes => ToolEffect::Changes {
                confirm: confirm.map(|reason| ToolConfirmation {
                    reason,
                    when: confirm_when,
                }),
                receipt,
            },
        };
        Ok(Self {
            effect,
            summary,
            label,
            paths,
            path_lookup,
            ids,
            always_allow_by,
            content_by,
            untrusted_output,
            hears_request,
            mail,
            opens,
            card,
        })
    }
}

#[cfg(test)]
mod tests;
