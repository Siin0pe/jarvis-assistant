//! What the rules on a name need from a system (ADR-0234): each system's
//! `SystemNames` implements it.

/// What differs between systems in a bare name and in a rename.
pub(super) trait NameRules {
    /// Whether a rename to the same name in another case goes through.
    const CASE_ONLY_RENAME: bool;

    /// Whether `text` is refused as a bare name here.
    fn refuses(text: &str) -> bool;
}
