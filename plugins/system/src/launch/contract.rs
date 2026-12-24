//! What opening an application needs from a system (ADR-0014): each system's
//! `SystemApps` implements it.

use crate::apps::App;
use crate::error::SystemError;

/// Lists the applications the system can open.
pub(super) trait AppList {
    /// The applications, sorted by name.
    ///
    /// # Errors
    ///
    /// This system lists none.
    fn apps(&self) -> Result<Vec<App>, SystemError>;
}
