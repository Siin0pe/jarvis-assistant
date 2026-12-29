//! The days a request is checked for.

/// A day the request must name too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Day {
    Tomorrow,
    AfterTomorrow,
}
