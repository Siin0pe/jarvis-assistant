//! Jarvis's own folders the HUD may open (`folder.open`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A folder of Jarvis the HUD opens in the system's file manager. The HUD
/// names which, never a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum JarvisFolder {
    /// The data folder.
    Data,
    /// The logs, in the data folder.
    Logs,
    /// The models folder, `<data>/models/` or the chosen one (ADR-0128).
    Models,
}

#[cfg(test)]
mod tests {
    use super::JarvisFolder;

    #[test]
    fn a_folder_is_named_never_given_as_a_path() -> serde_json::Result<()> {
        assert_eq!(
            serde_json::from_str::<JarvisFolder>(r#""data""#)?,
            JarvisFolder::Data
        );
        assert_eq!(
            serde_json::from_str::<JarvisFolder>(r#""logs""#)?,
            JarvisFolder::Logs
        );
        assert_eq!(
            serde_json::from_str::<JarvisFolder>(r#""models""#)?,
            JarvisFolder::Models
        );
        assert!(serde_json::from_str::<JarvisFolder>(r#""C:\\Windows""#).is_err());
        Ok(())
    }
}
