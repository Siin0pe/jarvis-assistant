//! A transcript as the listening reads it, for the listening tests: its
//! length only matters to the journal.

use jarvis_core::{FollowUp, Said};

/// A transcript read as `follow_up`.
pub(crate) fn said(follow_up: FollowUp) -> Said {
    Said {
        follow_up,
        words: 6,
        chars: 32,
    }
}
