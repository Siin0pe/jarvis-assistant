//! The other systems: the applications are not listed yet.

use super::contract::AppList;
use crate::apps::App;
use crate::error::SystemError;

/// The system's applications.
pub(super) struct SystemApps;

impl AppList for SystemApps {
    fn apps(&self) -> Result<Vec<App>, SystemError> {
        Err(SystemError::Unavailable("opening an application"))
    }
}
