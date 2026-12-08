//! Whether Jarvis starts with the computer (JAR-189).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Jarvis's start with the computer, as `autostart.get` and `autostart.set`
/// answer it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Autostart {
    /// Whether the system holds Jarvis's start entry. Read from the system
    /// at each answer, never from a value Jarvis keeps.
    pub enabled: bool,
    /// Whether to ask the user: they never answered, and Jarvis does not
    /// start with the computer. `autostart.set`, either way, is the answer.
    pub ask: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_autostart_answer_carries_whether_to_ask() {
        assert_eq!(
            serde_json::to_value(Autostart {
                enabled: true,
                ask: false,
            })
            .unwrap(),
            serde_json::json!({ "enabled": true, "ask": false })
        );
    }
}
