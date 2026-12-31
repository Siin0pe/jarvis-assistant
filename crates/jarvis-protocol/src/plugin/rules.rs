//! What the permission gate judges a tool by, once its manifest is read
//! (ADR-0116). `ToolPolicy` is the manifest's flat text, which a plugin
//! writes and the HUD reads; `ToolRules` is the same tool parsed: the effect
//! is neutral, and every other field keeps what only its kind of tool may
//! use. The gate keeps `ToolRules` alone, so no decision can meet a
//! combination the manifest's check refuses.

use std::collections::HashSet;

use super::access::{MailUse, PathLookup, ToolAsk, ToolEffect};
use super::card::{CardField, CardFieldKind};
use super::manifest::ToolPolicy;
use super::manifest_error::{DuplicateKind, ManifestError};
use crate::tool::{Localized, ToolLabel};

/// A tool as the gate judges it. Its name is the key the gate keeps it
/// under, written there alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolRules {
    /// What the tool does, in neutral terms (declared in the manifest).
    pub effect: ToolEffect,
    /// It reads one level only, the path it is given and what is directly in
    /// it (`ToolPolicy::shallow`), for a read.
    pub shallow: bool,
    /// The sentence said as a slow read starts (ADR-0108).
    pub slow: Option<Localized>,
    /// The sentence the user reads once a change succeeded (ADR-0132).
    pub receipt: Option<Localized>,
    /// Ask only when this argument is present and not empty.
    pub confirm_when: Option<String>,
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

impl ToolRules {
    /// Whether the tool only reads: neither announced nor asked by default.
    #[must_use]
    pub const fn reads_only(&self) -> bool {
        !self.effect.changes
    }

    /// Whether the tool reads one level only.
    #[must_use]
    pub const fn shallow(&self) -> bool {
        self.shallow
    }

    /// Whether the tool has an effect that asks by default or each time.
    #[must_use]
    pub const fn asks(&self) -> bool {
        !matches!(self.effect.ask, ToolAsk::Never)
    }

    /// The sentence said as a slow read starts.
    #[must_use]
    pub fn slow(&self) -> Option<&Localized> {
        if self.effect.changes {
            None
        } else {
            self.slow.as_ref()
        }
    }

    /// Whether `policy` parses, without building anything: the manifest's
    /// check reads it borrowed and allocates nothing but an error.
    ///
    /// # Errors
    ///
    /// What disagrees: an effect that asks on a read
    /// ([`ManifestError::ReadOnlyConfirm`]), an argument to confirm by
    /// without an effect that asks ([`ManifestError::ConfirmWhenWithoutConfirm`]),
    /// a wait sentence or a receipt on a tool that changes something
    /// ([`ManifestError::SlowAnnounced`], [`ManifestError::ReceiptWithoutChange`]),
    /// a shallow change ([`ManifestError::ShallowChange`]), a `pathLookup`
    /// with no paths or on a tool whose effect asks
    /// ([`ManifestError::PathLookupWithoutPaths`],
    /// [`ManifestError::SpokenFoldersWithConfirm`]), or files opened by a tool
    /// that does more than read one ([`ManifestError::OpensMoreThanAFile`],
    /// [`ManifestError::OpensAsTrusted`], [`ManifestError::BadExtension`]).
    pub fn check(policy: &ToolPolicy) -> Result<(), ManifestError> {
        let name = || policy.name.clone();
        if !policy.card.is_empty() && !policy.effect.changes {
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
        if policy.confirm_when.is_some() && matches!(policy.effect.ask, ToolAsk::Never) {
            return Err(ManifestError::ConfirmWhenWithoutConfirm(name()));
        }
        if policy.receipt.is_some() && !policy.effect.changes {
            return Err(ManifestError::ReceiptWithoutChange(name()));
        }
        if policy.shallow && policy.effect.changes {
            return Err(ManifestError::ShallowChange(name()));
        }
        if policy.path_lookup.is_some() && policy.paths.is_empty() {
            return Err(ManifestError::PathLookupWithoutPaths(name()));
        }
        if policy.path_lookup == Some(PathLookup::SpokenFolders)
            && !matches!(policy.effect.ask, ToolAsk::Never)
        {
            return Err(ManifestError::SpokenFoldersWithConfirm(name()));
        }
        if !policy.opens.is_empty() {
            if policy.effect.changes || path_argument(&policy.paths).is_none() {
                return Err(ManifestError::OpensMoreThanAFile(name()));
            }
            if !policy.untrusted_output {
                return Err(ManifestError::OpensAsTrusted(name()));
            }
            if let Some(bad) = policy.opens.iter().find(|name| !is_extension(name)) {
                return Err(ManifestError::BadExtension(bad.clone()));
            }
        }
        if policy.slow.is_some() && policy.effect.changes {
            return Err(ManifestError::SlowAnnounced(name()));
        }
        if !policy.effect.changes && !matches!(policy.effect.ask, ToolAsk::Never) {
            return Err(ManifestError::ReadOnlyConfirm(name()));
        }
        Ok(())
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
            effect,
            shallow,
            confirm_when,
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
        let path_lookup = path_lookup.unwrap_or(if effect.changes {
            PathLookup::Exact
        } else {
            PathLookup::SpokenFolders
        });
        Ok(Self {
            effect,
            shallow,
            slow,
            receipt,
            confirm_when,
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
