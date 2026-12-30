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
    /// before the card and named in the title and receipt of a sending tool.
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
}
