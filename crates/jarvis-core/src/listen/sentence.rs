//! [`Sentence`]: what the listening knew of a sentence that went to the short
//! intent request.

use super::follow_up::Said;

/// What the listening knew of a judged sentence when its transcript came.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sentence {
    pub(super) said: Said,
    /// Said in a window, or started in one.
    pub(super) in_window: bool,
    /// It cut Jarvis's voice (`voice.bargein`).
    pub(super) cut_jarvis: bool,
}
