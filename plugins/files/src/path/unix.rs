//! Linux's and macOS's rules: a `:` is an ordinary character in a bare name, and
//! a rename that changes only the case gets no exception.

use super::contract::NameRules;

pub(super) struct SystemNames;

impl NameRules for SystemNames {
    /// Not on a volume that ignores case, where Linux's `RENAME_NOREPLACE`
    /// finds the target. A volume that tells case apart never asks.
    const CASE_ONLY_RENAME: bool = false;

    /// Never for a `:`.
    fn refuses(_text: &str) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::{NameRules as _, SystemNames};

    #[test]
    fn a_colon_is_an_ordinary_character() {
        assert!(!SystemNames::refuses("notes.txt:stream"));
    }
}
