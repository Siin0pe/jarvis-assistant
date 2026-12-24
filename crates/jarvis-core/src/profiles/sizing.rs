//! What the manager remembers to size the context of a launch
//! (`context_size.rs`), apart so the manager and it do not import each other.

use std::collections::HashMap;

use jarvis_protocol::{Bytes, ContextSize, Mib, ModelProfileId};

/// What sizes the context of the next launch.
#[derive(Debug, Default)]
pub(super) struct ContextSizing {
    pub(super) choice: ContextSize,
    /// The card's video memory, `None` while unknown.
    pub(super) card: Option<Mib>,
    /// The video memory of each model of the built-in catalogue at 32k, and
    /// what each token of context takes. A profile not listed keeps its
    /// `ctxSize`.
    pub(super) models: HashMap<ModelProfileId, (Mib, Bytes)>,
    /// The size the last launch asked for, whatever it got.
    pub(super) asked: Option<u32>,
    /// The first load of Jarvis runs: a size chosen meanwhile is launched
    /// after it, rather than cancelling it.
    pub(super) first_load: bool,
}
