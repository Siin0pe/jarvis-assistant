//! Linux: the nice value of the calling thread. Linux keeps it per thread
//! (`sched(7)`), and a thread inherits its creator's: a thread a library
//! starts from a raised one (ONNX Runtime's pool) is raised too.

use std::io;

use rustix::io::Errno;
use rustix::process::{Resource, getpriority_process, getrlimit, setpriority_process};
use rustix::thread::gettid;

use super::level::{Priority, Raised, VOICE_NICE};

pub(super) fn raise_current() -> io::Result<Raised> {
    let thread = Some(gettid());
    let before = getpriority_process(thread)?;
    if before > VOICE_NICE {
        match setpriority_process(thread, VOICE_NICE) {
            Ok(()) => {}
            // Without `CAP_SYS_NICE`, a thread may go down to the nice value
            // its `RLIMIT_NICE` allows, and no lower (`getrlimit(2)`).
            Err(Errno::ACCESS | Errno::PERM) => {
                if let Some(allowed) = within_limit(before, lowest_allowed_nice()) {
                    setpriority_process(thread, allowed)?;
                }
            }
            Err(error) => return Err(error.into()),
        }
    }
    Ok(Raised {
        before: Priority::Nice(before),
        after: Priority::Nice(getpriority_process(thread)?),
    })
}

pub(super) fn current() -> io::Result<Priority> {
    Ok(Priority::Nice(getpriority_process(Some(gettid()))?))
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
    use super::*;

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
