//! macOS: the quality of service class of the calling thread, which any
//! program may set for its own threads (`pthread/qos.h`).

use std::io;

use libc::{pthread_get_qos_class_np, pthread_self, pthread_set_qos_class_self_np, qos_class_t};

use super::contract::{PriorityError, ThreadPriority};
use super::level::{Priority, Raised};

/// The system's thread priority.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SystemPriority;

impl ThreadPriority for SystemPriority {
    fn raise_current(&self) -> Result<Raised, PriorityError> {
        raise_current().map_err(PriorityError)
    }

    fn current(&self) -> Result<Priority, PriorityError> {
        current().map_err(PriorityError)
    }
}

/// `QOS_CLASS_USER_INTERACTIVE`: work the user is waiting on right now.
const USER_INTERACTIVE: u32 = 0x21;

fn raise_current() -> io::Result<Raised> {
    let before = qos_class()?;
    if before != USER_INTERACTIVE {
        // SAFETY: sets the calling thread's own class; no pointer.
        let status =
            unsafe { pthread_set_qos_class_self_np(qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0) };
        if status != 0 {
            return Err(io::Error::from_raw_os_error(status));
        }
    }
    Ok(Raised {
        before: Priority::QosClass(before),
        after: Priority::QosClass(qos_class()?),
    })
}

fn current() -> io::Result<Priority> {
    qos_class().map(Priority::QosClass)
}

/// The calling thread's class, read as a number: the system may hold a
/// class `qos_class_t` does not list, which a Rust enum must not receive.
fn qos_class() -> io::Result<u32> {
    let mut class: u32 = 0;
    let mut relative: libc::c_int = 0;
    // SAFETY: both pointers are to live locals of the right size
    // (`qos_class_t` is `repr(u32)`); `pthread_self` is the calling thread.
    let status = unsafe {
        pthread_get_qos_class_np(
            pthread_self(),
            (&raw mut class).cast::<qos_class_t>(),
            &raw mut relative,
        )
    };
    if status == 0 {
        Ok(class)
    } else {
        Err(io::Error::from_raw_os_error(status))
    }
}
