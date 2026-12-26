//! Windows: the windows the taskbar shows, brought to the front, placed, or
//! asked to close.
//!
//! Windows lets a process set the foreground window only when it was started by
//! the program in front, received the last input event, or a few other cases
//! ([`SetForegroundWindow`]'s conditions). Jarvis's plugins are background
//! processes, and another program than Jarvis is often in front: this one
//! first sends an empty mouse event, which moves and clicks nothing and makes
//! it the last to have had an input, as Microsoft's `PowerToys` does
//! (`FancyZonesWindowUtils::SwitchToWindow`). When that is refused, it attaches
//! its thread's input to that of the window in front for a second try.
//!
//! [`SetForegroundWindow`]: https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow

mod actions;
mod handles;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::sync_channel;
use std::time::{Duration, Instant};

use winsafe::{
    AttachThreadInput, EnumWindows, GetCurrentThreadId, HPROCESS, HVERSIONINFO, HWND, HwKbMouse,
    HwndPlace, MOUSEINPUT, POINT, SIZE, SendInput, SysResult, co,
};

use self::handles::{FRONT_POLL, FRONT_WAIT, Looks, area_of, handle_of};
use crate::contract::WindowManager;
use crate::error::DesktopError;
use crate::window::{AppName, Arrangement, CloseOutcome, Place, RaiseOutcome, Window};

/// Windows read at most, proposed: far above what a taskbar holds, a bound on
/// what a program that opens windows without end could make Jarvis read.
const WINDOWS_MAX: usize = 200;

/// The process that draws the frame of every Store application: its name
/// says nothing of the application, the window's title does.
const STORE_FRAME: &str = "ApplicationFrameHost";

/// The system's windows.
pub(crate) struct SystemWindows;

impl WindowManager for SystemWindows {
    fn windows(&self) -> Result<Vec<Window>, DesktopError> {
        let mut windows = Vec::new();
        // From the front to the back. Stopping at the bound is reported as an
        // error, and is none.
        let read: SysResult<()> = EnumWindows(|handle: HWND| {
            windows.extend(shown(&handle));
            windows.len() < WINDOWS_MAX
        });
        if windows.len() < WINDOWS_MAX {
            read.map_err(DesktopError::system("the windows could not be listed"))?;
        }
        Ok(windows)
    }

    fn raise(&self, window: &Window) -> Result<RaiseOutcome, DesktopError> {
        let id = window.id;
        // One wait for the restore, one for the front.
        let limit = if matches!(window.place, Place::Minimized) {
            FRONT_WAIT * 2
        } else {
            FRONT_WAIT
        };
        let deadline = Instant::now() + limit;
        // No answer in time is read below: the window is not in front.
        let _asked: Option<()> = within(&RAISING, limit, move || ask_front(id, deadline));
        Ok(outcome(deadline, || is_in_front(id), || is_shown(id)))
    }

    fn place(&self, window: &Window, arrangement: Arrangement) -> Result<(), DesktopError> {
        actions::place(window, arrangement)
    }

    fn close(&self, window: &Window) -> Result<CloseOutcome, DesktopError> {
        actions::close(window)
    }
}

/// Waits until `deadline` for the window to be `in_front`, else says whether
/// it is still `shown`.
fn outcome(
    deadline: Instant,
    mut in_front: impl FnMut() -> bool,
    shown: impl FnOnce() -> bool,
) -> RaiseOutcome {
    while !in_front() {
        if Instant::now() >= deadline {
            return if shown() {
                RaiseOutcome::Behind
            } else {
                RaiseOutcome::Gone
            };
        }
        std::thread::sleep(FRONT_POLL);
    }
    RaiseOutcome::InFront
}

/// Whether a window is being brought to the front: one at a time, so a
/// program that never answers holds one thread at most.
static RAISING: AtomicBool = AtomicBool::new(false);

/// Runs `ask` on a thread of its own, waited for at most `limit`, unless one
/// is already `busy`: once the inputs are attached, the system may wait for
/// the program in front, and one that no longer answers would hold the
/// caller for ever. The thread ends when that program answers or closes.
/// `None` when nothing answered in time.
fn within<T: Send + 'static>(
    busy: &'static AtomicBool,
    limit: Duration,
    ask: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    /// Frees `busy` once the thread is done, a panic included.
    struct Done(&'static AtomicBool);
    impl Drop for Done {
        fn drop(&mut self) {
            self.0.store(false, Ordering::Release);
        }
    }
    if busy.swap(true, Ordering::AcqRel) {
        return None;
    }
    let done = Done(busy);
    let (sender, receiver) = sync_channel(1);
    std::thread::Builder::new()
        .name("raise-window".to_owned())
        .spawn(move || {
            let answer = ask();
            drop(done);
            // Nobody waits any more when it comes too late.
            let _late: Result<(), _> = sender.send(answer);
        })
        .ok()?;
    receiver.recv_timeout(limit).ok()
}

/// Asks the system to put the window numbered `id` in front, restored when
/// it is minimized. What it refuses, a window of a program run as
/// administrator for one, is read by the caller: the window does not come.
/// Nothing new is asked of a window not restored [`FRONT_WAIT`] before
/// `deadline`: one that came after the answer would take the focus from what
/// the user does by then. What a frozen program was asked before may still
/// happen when it answers again.
fn ask_front(id: usize, deadline: Instant) {
    let Some(handle) = handle_of(id) else {
        return;
    };
    if handle.IsIconic() {
        // Asked, not waited for: the program may no longer answer.
        let _asked: SysResult<()> = handle.ShowWindowAsync(co::SW::RESTORE);
        // A minimized window is refused the front.
        while handle.IsIconic() {
            // The rest of the time is for the front.
            if Instant::now() + FRONT_WAIT >= deadline {
                return;
            }
            std::thread::sleep(FRONT_POLL);
        }
    }
    let _above: SysResult<()> = handle.SetWindowPos(
        HwndPlace::Place(co::HWND_PLACE::TOP),
        POINT::default(),
        SIZE::default(),
        co::SWP::ASYNCWINDOWPOS | co::SWP::NOMOVE | co::SWP::NOSIZE,
    );
    let _last_input: SysResult<u32> = SendInput(&[HwKbMouse::Mouse(MOUSEINPUT::default())]);
    if handle.SetForegroundWindow() {
        return;
    }
    let _attached = Attached::to_foreground();
    let _allowed: bool = handle.SetForegroundWindow();
}

/// Whether the window numbered `id` is still open, minimized or not. A window
/// the system cloaks counts as open, as one on another virtual desktop is. A
/// Store application closed at this very moment may be cloaked too, and is
/// then said to be open: an accepted limit.
fn is_shown(id: usize) -> bool {
    handle_of(id).is_some_and(|handle| handle.IsWindowVisible())
}

/// Whether the window numbered `id`, no longer minimized, or a dialog it owns
/// has the focus.
fn is_in_front(id: usize) -> bool {
    // A window with no owner is its own root owner.
    HWND::GetForegroundWindow()
        .and_then(|front| front.GetAncestor(co::GA::ROOTOWNER))
        .is_some_and(|root| root.ptr().addr() == id && !root.IsIconic())
}

/// The window of `handle` when the taskbar shows it and it has a title.
fn shown(handle: &HWND) -> Option<Window> {
    if !Looks::of(handle).in_taskbar() {
        return None;
    }
    let title = handle.GetWindowText().ok()?;
    if title.trim().is_empty() {
        return None;
    }
    let image = image_of(handle);
    let program = image
        .as_deref()
        .and_then(|image| Path::new(image).file_stem())
        .map_or_default(|stem| stem.to_string_lossy().into_owned());
    let app = if program.is_empty() || program == STORE_FRAME {
        AppName::Title(name_in(&title).to_owned())
    } else {
        let described = image.as_deref().and_then(description);
        AppName::Program(described.unwrap_or_else(|| program.clone()))
    };
    Some(Window {
        id: handle.ptr().addr(),
        app,
        program,
        title,
        place: place(handle),
        pinned: handle.style_ex().has(co::WS_EX::TOPMOST),
    })
}

/// The name an application writes at the end of its `title`, after what it
/// shows (« Letter - Notes »); the whole title without one.
fn name_in(title: &str) -> &str {
    title
        .rsplit_once(" - ")
        .map_or(title, |(_, name)| name)
        .trim()
}

/// Where the window is, and whether it covers its screen. Both areas come from
///  this process's view of the desktop, so the display scale, which
/// changes what a process unaware of it reads, changes both alike.
fn place(handle: &HWND) -> Place {
    if handle.IsIconic() {
        return Place::Minimized;
    }
    let monitor = handle.MonitorFromWindow(co::MONITOR::DEFAULTTONEAREST);
    // The screen without the taskbar, which a maximized window leaves visible.
    let covers = handle
        .GetWindowRect()
        .and_then(|window| Ok(area_of(window).covers(area_of(monitor.GetMonitorInfo()?.rcWork))))
        .unwrap_or(false);
    Place::OnScreen {
        screen: monitor.ptr().addr(),
        covers,
    }
}

/// The path of the program that owns the window, `None` when the system
/// refuses to say.
fn image_of(handle: &HWND) -> Option<String> {
    let (_, process) = handle.GetWindowThreadProcessId();
    HPROCESS::OpenProcess(co::PROCESS::QUERY_LIMITED_INFORMATION, false, process)
        .ok()?
        .QueryFullProcessImageName(co::PROCESS_NAME::WIN32)
        .ok()
}

/// What the program at `image` says it is (« Nova Internet Browser »),
/// as the Task Manager shows it.
fn description(image: &str) -> Option<String> {
    let version = HVERSIONINFO::GetFileVersionInfo(image).ok()?;
    let language = *version.langs_and_cps().ok()?.first()?;
    let text = version.str_val(language, "FileDescription").ok()?;
    let text = text.trim_matches(|letter: char| letter == '\0' || letter.is_whitespace());
    (!text.is_empty()).then(|| text.to_owned())
}

/// This thread's input attached to the foreground window's thread, detached
/// when this drops.
struct Attached {
    /// This thread and the foreground one, when they were attached.
    threads: Option<(u32, u32)>,
}

impl Attached {
    fn to_foreground() -> Self {
        let ours = GetCurrentThreadId();
        let threads = HWND::GetForegroundWindow()
            .map(|front| front.GetWindowThreadProcessId().0)
            .filter(|theirs| {
                *theirs != 0 && *theirs != ours && AttachThreadInput(ours, *theirs, true).is_ok()
            })
            .map(|theirs| (ours, theirs));
        Self { threads }
    }
}

impl Drop for Attached {
    fn drop(&mut self) {
        if let Some((ours, theirs)) = self.threads {
            // Refused only when the other thread ended, which detaches it.
            let _detached: SysResult<()> = AttachThreadInput(ours, theirs, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_names_its_application_last() {
        assert_eq!(name_in("Your Music receipt - Mail"), "Mail");
        assert_eq!(name_in("Calculator"), "Calculator");
    }

    #[test]
    fn a_program_is_named_by_its_own_description() {
        let system = known_folders::get_known_folder_path(known_folders::KnownFolder::System)
            .expect("the system's folder");
        let named = |file: &str| description(&system.join(file).to_string_lossy());
        assert!(named("kernel32.dll").is_some());
        assert_eq!(named("no-such-file.dll"), None);
    }

    #[test]
    fn a_program_that_never_answers_holds_one_thread_at_most() {
        static BUSY: AtomicBool = AtomicBool::new(false);
        let (release, blocked) = sync_channel::<()>(0);
        let limit = Duration::from_millis(20);
        assert!(within(&BUSY, limit, move || blocked.recv().is_ok()).is_none());
        assert!(within(&BUSY, limit, || ()).is_none());
        assert!(BUSY.load(Ordering::Acquire));
        drop(release);
        let deadline = Instant::now() + Duration::from_secs(10);
        while within(&BUSY, limit, || ()).is_none() {
            assert!(Instant::now() < deadline, "never free again");
            std::thread::sleep(FRONT_POLL);
        }
    }

    #[test]
    fn an_open_window_that_does_not_come_is_behind_and_never_gone() {
        let soon = || Instant::now() + FRONT_POLL;
        assert_eq!(outcome(soon(), || false, || true), RaiseOutcome::Behind);
        assert_eq!(outcome(soon(), || false, || false), RaiseOutcome::Gone);
        let mut looks = 0;
        let late = || {
            looks += 1;
            looks == 3
        };
        let long = Instant::now() + Duration::from_secs(10);
        assert_eq!(outcome(long, late, || false), RaiseOutcome::InFront);
    }

    #[test]
    fn a_window_closed_meanwhile_is_said_gone_and_not_behind() {
        let closed = Window {
            id: usize::MAX,
            app: AppName::Program("Notes".to_owned()),
            program: "notes".to_owned(),
            title: "Notes".to_owned(),
            place: Place::Minimized,
            pinned: false,
        };
        assert!(matches!(
            SystemWindows.raise(&closed),
            Ok(RaiseOutcome::Gone)
        ));
    }

    /// A session with no desktop, as a service has, lists none.
    #[test]
    fn every_window_listed_has_a_title_an_application_and_a_handle() {
        for window in SystemWindows.windows().expect("listed") {
            assert!(!window.title.trim().is_empty(), "{window:?}");
            assert!(!window.app.as_str().is_empty(), "{window:?}");
        }
    }
}
