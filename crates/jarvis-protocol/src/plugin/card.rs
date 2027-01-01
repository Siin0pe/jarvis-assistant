//! The fields a tool declares for its approval card (JAR-822): one argument
//! of its JSON arguments, how it reads, and its label. The core renders them
//! without knowing what the tool does; an argument no field names is shown
//! raw.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::tool::Localized;

/// How a declared card field reads on the approval card.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CardFieldKind {
    /// A labelled line, `Label : value`.
    #[default]
    Line,
    /// A labelled recipient field: the people an action goes to, checked
    /// before the card.
    People,
    /// A long text, shown alone after an empty line, after the other fields.
    Text,
}

/// One field of a tool's approval card, as its manifest or its known
/// service declares it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct CardField {
    /// JSON pointer of the argument, one key such as `/to`.
    pub at: String,
    /// How the field reads on the card.
    #[serde(default)]
    pub kind: CardFieldKind,
    /// The label the user reads, in each language; required for `line` and
    /// `people`, absent for `text`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<Localized>,
    /// The action goes to the people of this `people` field: a call that
    /// names nobody is refused, and its title and receipt name who gets it.
    /// Never on a draft, which goes to nobody yet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub required: bool,
}
