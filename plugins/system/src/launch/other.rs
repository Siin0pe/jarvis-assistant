//! The other systems: the applications are not listed yet.

use crate::apps::App;
use crate::error::SystemError;

pub(super) const fn apps() -> Result<Vec<App>, SystemError> {
    Err(SystemError::Unavailable("opening an application"))
}
