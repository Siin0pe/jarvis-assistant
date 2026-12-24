//! Windows: the windows the taskbar shows, and one brought to the front.
//!
//! Windows lets a process set the foreground window only when it shares the
//! input of the thread that has it ([`SetForegroundWindow`]'s conditions).
//! Jarvis's plugins are background processes: this one attaches its thread's
//! input to that thread for the call, then detaches it. The writing plugin's
//! `selection/windows/focus.rs` gives the focus back in a similar way.
//!
//! [`SetForegroundWindow`]: https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::sync_channel;
use std::time::{Duration, Instant};

use winsafe::{
    AttachThreadInput, DwmAttr, EnumWindows, GetCurrentThreadId, HPROCESS, HVERSIONINFO, HWND,
    HwndPlace, POINT, RECT, SIZE, SysResult, co,
};

use crate::area::Area;
use crate::contract::WindowManager;
use crate::error::DesktopError;
use crate::window::{AppName, Place, Window};

/// Windows read at most, proposed: far above what a taskbar holds, a bound on
/// what a program that opens windows without end could make Jarvis read.
const WINDOWS_MAX: usize = 200;

/// How long a window may take to come to the front: what the writing plugin
/// gives its own.
const FRONT_WAIT: Duration = Duration::from_millis(500);

/// How often the foreground window is looked at meanwhile.
const FRONT_POLL: Duration = Duration::from_millis(10);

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

    fn raise(&self, window: &Window) -> Result<(), DesktopError> {
        let deadline = Instant::now() + FRONT_WAIT;
        let id = window.id;
        within(&RAISING, FRONT_WAIT, move || ask_front(id))??;
        while !is_in_front(id) {
            if Instant::now() >= deadline {
                return Err(refused("the system kept another one in front"));
            }
            std::thread::sleep(FRONT_POLL);
        }
        Ok(())
    }
}

/// The refusal to bring a window to the front, for the reason `message`.
fn refused(message: &str) -> DesktopError {
    DesktopError::System {
        what: "the window could not be brought to the front",
        message: message.to_owned(),
    }
}

/// Whether a window is being brought to the front: one at a time, so a
/// program that never answers holds one thread at most.
static RAISING: AtomicBool = AtomicBool::new(false);

/// Runs `ask` on a thread of its own, waited for at most `limit`, unless one
/// is already `busy`: once the inputs are attached, the system may wait for
/// the program in front, and one that no longer answers would hold the
/// caller for ever. The thread ends when that program answers or closes.
fn within<T: Send + 'static>(
    busy: &'static AtomicBool,
    limit: Duration,
    ask: impl FnOnce() -> T + Send + 'static,
) -> Result<T, DesktopError> {
    /// Frees `busy` once the thread is done, a panic included.
    struct Done(&'static AtomicBool);
    impl Drop for Done {
        fn drop(&mut self) {
            self.0.store(false, Ordering::Release);
        }
    }
    let silent = || refused("the program in front does not answer");
    if busy.swap(true, Ordering::AcqRel) {
        return Err(silent());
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
        .map_err(|error| refused(&error.to_string()))?;
    receiver.recv_timeout(limit).map_err(|_late| silent())
}

/// Asks the system to put the window numbered `id` in front, restored when
/// it is minimized.
fn ask_front(id: usize) -> Result<(), DesktopError> {
    let handle = handle_of(id).ok_or_else(|| refused("it was closed"))?;
    let _attached = Attached::to_foreground();
    if handle.IsIconic() {
        // Asked, not waited for: the program may no longer answer.
        handle
            .ShowWindowAsync(co::SW::RESTORE)
            .map_err(|error| refused(&error.to_string()))?;
    }
    handle
        .SetWindowPos(
            HwndPlace::Place(co::HWND_PLACE::TOP),
            POINT::default(),
            SIZE::default(),
            co::SWP::ASYNCWINDOWPOS | co::SWP::NOMOVE | co::SWP::NOSIZE,
        )
        .map_err(|error| refused(&error.to_string()))?;
    // A refusal is read by the caller: the window never comes to the front.
    let _foreground: bool = handle.SetForegroundWindow();
    Ok(())
}

/// Whether the window numbered `id`, or a dialog it owns, has the focus.
fn is_in_front(id: usize) -> bool {
    let is_it = |handle: &HWND| handle.ptr().addr() == id;
    HWND::GetForegroundWindow().is_some_and(|front| {
        is_it(&front)
            || front
                .GetAncestor(co::GA::ROOTOWNER)
                .is_some_and(|owner| is_it(&owner))
    })
}

/// The system's handle of the window numbered `id`, found among the windows
/// open now: no number is trusted as a handle.
fn handle_of(id: usize) -> Option<HWND> {
    let mut found = None;
    // Stopping at the window found is reported as an error.
    let _stopped: SysResult<()> = EnumWindows(|handle: HWND| {
        let other = handle.ptr().addr() != id;
        if !other {
            found = Some(handle);
        }
        other
    });
    found
}

/// What decides whether the taskbar shows a window.
#[derive(Debug, Clone, Copy)]
struct Looks {
    visible: bool,
    /// Made invisible by the system: a Store application at rest, another
    /// virtual desktop.
    cloaked: bool,
    /// Another window's dialog.
    owned: bool,
    style: co::WS_EX,
}

impl Looks {
    fn of(handle: &HWND) -> Self {
        Self {
            visible: handle.IsWindowVisible(),
            cloaked: matches!(
                handle.DwmGetWindowAttribute(co::DWMWA::CLOAKED),
                Ok(DwmAttr::Cloaked(by)) if by.raw() != 0
            ),
            owned: handle.GetWindow(co::GW::OWNER).is_ok(),
            style: handle.style_ex(),
        }
    }

    /// Whether the taskbar shows it, by its documented rule.
    fn in_taskbar(self) -> bool {
        let apart = self.owned
            || self.style.has(co::WS_EX::TOOLWINDOW)
            || self.style.has(co::WS_EX::NOACTIVATE);
        self.visible && !self.cloaked && (!apart || self.style.has(co::WS_EX::APPWINDOW))
    }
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
    let area = |rect: RECT| Area {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    };
    let monitor = handle.MonitorFromWindow(co::MONITOR::DEFAULTTONEAREST);
    // The screen without the taskbar, which a maximized window leaves visible.
    let covers = handle
        .GetWindowRect()
        .and_then(|window| Ok(area(window).covers(area(monitor.GetMonitorInfo()?.rcWork))))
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
    fn the_taskbar_shows_no_hidden_window_nor_another_s_dialog() {
        let plain = Looks {
            visible: true,
            cloaked: false,
            owned: false,
            style: co::WS_EX::default(),
        };
        let with = |style| Looks { style, ..plain };
        assert!(plain.in_taskbar());
        let hidden = [
            Looks {
                visible: false,
                ..plain
            },
            Looks {
                cloaked: true,
                ..plain
            },
            Looks {
                owned: true,
                ..plain
            },
            with(co::WS_EX::TOOLWINDOW),
            with(co::WS_EX::NOACTIVATE),
        ];
        assert!(!hidden.into_iter().any(Looks::in_taskbar));
        // A window that asks for its button has it.
        assert!(with(co::WS_EX::APPWINDOW | co::WS_EX::TOOLWINDOW).in_taskbar());
    }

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
        assert!(within(&BUSY, limit, move || blocked.recv().is_ok()).is_err());
        assert!(within(&BUSY, limit, || ()).is_err());
        assert!(BUSY.load(Ordering::Acquire));
        drop(release);
        let deadline = Instant::now() + Duration::from_secs(10);
        while within(&BUSY, limit, || ()).is_err() {
            assert!(Instant::now() < deadline, "never free again");
            std::thread::sleep(FRONT_POLL);
        }
    }

    #[test]
    fn a_closed_window_is_never_brought_to_the_front() {
        let closed = Window {
            id: usize::MAX,
            app: AppName::Program("Notes".to_owned()),
            program: "notes".to_owned(),
            title: "Notes".to_owned(),
            place: Place::Minimized,
            pinned: false,
        };
        assert!(SystemWindows.raise(&closed).is_err());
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
