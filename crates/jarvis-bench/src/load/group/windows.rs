//! A Windows job object: closing it kills every process the load started,
//! workers included.

use process_wrap::std::{CommandWrap, JobObject};

/// Puts `command` in a job object.
pub(crate) fn wrap(command: &mut CommandWrap) {
    command.wrap(JobObject);
}
