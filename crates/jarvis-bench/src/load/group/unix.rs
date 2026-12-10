//! A Unix process group: a kill reaches the leader and every worker it
//! started.

use process_wrap::std::{CommandWrap, ProcessGroup};

/// Puts `command` in a process group of its own.
pub(crate) fn wrap(command: &mut CommandWrap) {
    command.wrap(ProcessGroup::leader());
}
