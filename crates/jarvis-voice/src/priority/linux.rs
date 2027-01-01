//! Linux: the nice value of the calling thread. Linux keeps it per thread
//! (`sched(7)`), and a thread inherits its creator's: a thread a library
//! starts from a raised one (ONNX Runtime's pool) is raised too.
//!
//! A thread without `CAP_SYS_NICE` cannot lower its nice value itself: it
//! asks rtkit over D-Bus, as PipeWire does (ADR-0244), then falls back on
//! what its `RLIMIT_NICE` allows.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use dbus::blocking::Connection;
use rustix::io::Errno;
use rustix::process::{Resource, getpriority_process, getrlimit, setpriority_process};
use rustix::thread::gettid;

use super::contract::{PriorityError, ThreadPriority};
use super::level::{Priority, Raised, VOICE_NICE};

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

fn raise_current() -> io::Result<Raised> {
    let thread = Some(gettid());
    let before = getpriority_process(thread)?;
    if before > VOICE_NICE {
        match setpriority_process(thread, VOICE_NICE) {
            Ok(()) => {}
            Err(Errno::ACCESS | Errno::PERM) => raise_without_right(before)?,
            Err(error) => return Err(error.into()),
        }
    }
    Ok(Raised {
        before: Priority::Nice(before),
        after: Priority::Nice(getpriority_process(thread)?),
    })
}

fn current() -> io::Result<Priority> {
    Ok(Priority::Nice(getpriority_process(Some(gettid()))?))
}

/// Raises the calling thread without `CAP_SYS_NICE`: asks rtkit, then
/// takes what `RLIMIT_NICE` allows, and no lower (`getrlimit(2)`).
fn raise_without_right(before: i32) -> io::Result<()> {
    if !RTKIT_MISSING.load(Ordering::Relaxed) {
        match ask_rtkit(VOICE_NICE) {
            Ok(()) => return Ok(()),
            Err(error) => {
                tracing::debug!(%error, "rtkit did not raise the voice thread");
                RTKIT_MISSING.store(true, Ordering::Relaxed);
            }
        }
    }
    if let Some(allowed) = within_limit(before, lowest_allowed_nice()) {
        setpriority_process(Some(gettid()), allowed)?;
    }
    Ok(())
}

/// Set once rtkit refused or could not be reached: the next voice threads
/// go straight to `RLIMIT_NICE`, without another wait on the bus.
static RTKIT_MISSING: AtomicBool = AtomicBool::new(false);

/// How long the call to rtkit may take: libdbus's default for a method
/// call (`DBUS_TIMEOUT_USE_DEFAULT`, 25 s). A missing rtkit or system bus
/// answers at once.
const RTKIT_TIMEOUT: Duration = Duration::from_secs(25);

/// Asks rtkit (`org.freedesktop.RealtimeKit1.MakeThreadHighPriority`) to
/// give the calling thread the nice value `nice`.
fn ask_rtkit(nice: i32) -> Result<(), dbus::Error> {
    let bus = Connection::new_system()?;
    let rtkit = bus.with_proxy(
        "org.freedesktop.RealtimeKit1",
        "/org/freedesktop/RealtimeKit1",
        RTKIT_TIMEOUT,
    );
    let thread = u64::from(gettid().as_raw_nonzero().get().unsigned_abs());
    rtkit.method_call(
        "org.freedesktop.RealtimeKit1",
        "MakeThreadHighPriority",
        (thread, nice),
    )
}

/// The nice value to ask for when [`VOICE_NICE`] was refused: the lowest
/// the limit allows, if it is below `before`.
fn within_limit(before: i32, lowest: i32) -> Option<i32> {
    let allowed = lowest.max(VOICE_NICE);
    (allowed < before).then_some(allowed)
}

/// The lowest nice value `RLIMIT_NICE` lets this process take: `20 - limit`,
/// the limit counted from 1 (nice 19) to 40 (nice -20).
fn lowest_allowed_nice() -> i32 {
    match getrlimit(Resource::Nice).current {
        None => -20,
        Some(limit) => 20 - i32::try_from(limit.min(40)).unwrap_or(40),
    }
}

#[cfg(test)]
mod tests {
    use super::{VOICE_NICE, lowest_allowed_nice, within_limit};

    #[test]
    fn a_refused_nice_falls_back_on_the_limit_never_lower_than_before() {
        // RLIMIT_NICE at 0 (a desktop session's default): nothing allowed.
        assert_eq!(within_limit(0, 20), None);
        // A limit of 25 allows nice -5, above the voice's -10.
        assert_eq!(within_limit(0, -5), Some(-5));
        // A limit past the voice's value stops at it.
        assert_eq!(within_limit(0, -20), Some(VOICE_NICE));
        // A thread already above the limit stays where it is.
        assert_eq!(within_limit(-15, -5), None);
        assert_eq!(within_limit(-5, -5), None);
    }

    #[test]
    fn the_nice_limit_is_counted_from_twenty() {
        // The limit of the process running the tests: whatever it is, the
        // value stays within the nice range.
        let lowest = lowest_allowed_nice();
        assert!((-20..=20).contains(&lowest), "{lowest}");
    }
}
