//! Jarvis's own folders, which the permission gate refuses whatever the
//! settings say and the user answers (ADR-0028, ADR-0077).

/// Jarvis's own folders, as the application gives them to the gate.
#[derive(Debug, Clone, Copy)]
pub struct OwnFolders<'a> {
    /// The data folder: the settings, the permissions, the history.
    pub data: &'a str,
    /// The models folder, `<data>/models/` or the chosen one (ADR-0128):
    /// refused like the data folder, even when it does not exist yet.
    pub models: &'a str,
    /// The installation's folders: the programs (Jarvis's, the model
    /// server's, the plugins' servers) and the plugins' manifests, read at
    /// the next start. A write there would change what runs without a card
    /// (ADR-0060, ADR-0077).
    pub installation: &'a [&'a str],
}
