//! What the manager remembers to size the context of a launch
//! (`context_size.rs`), apart so the manager and it do not import each other.

use std::collections::HashMap;
use std::sync::Weak;

use jarvis_protocol::{Bytes, ContextSize, Mib, ModelProfileId, TurnId};

use crate::orchestrator::BetweenAnswers;

/// What sizes the context of the next launch.
#[derive(Debug, Default)]
pub(super) struct ContextSizing {
    pub(super) choice: ContextSize,
    /// The card's video memory, `None` while unknown.
    pub(super) card: Option<Mib>,
    /// The user runs the model on the processor (`GraphicsChoice::Processor`):
    /// the card's memory holds none of it.
    pub(super) on_processor: bool,
    /// The video memory of each model of the built-in catalogue at 32k, and
    /// what each token of context takes. A profile not listed keeps its
    /// `ctxSize`.
    pub(super) models: HashMap<ModelProfileId, (Mib, Bytes)>,
    /// The choice and the size of the last launch, whatever it got: the
    /// same choice giving the same size is not tried again after a fall back.
    pub(super) asked: Option<(ContextSize, u32)>,
    /// The last answer seen ending.
    pub(super) ended: Option<TurnId>,
    /// Where a restart waits for its turn, set at assembly.
    pub(super) answers: Option<Weak<dyn BetweenAnswers>>,
    /// The first load of Jarvis runs: a size chosen meanwhile is launched
    /// after it, rather than cancelling it.
    pub(super) first_load: bool,
}
