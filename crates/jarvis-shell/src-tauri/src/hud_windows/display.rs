//! The settings « Affichage » applied to the windows (ADR-0247): the main
//! window's mode, screen, size and enlargement, and the screen the orb sits
//! on. `display.screens` answers what they choose from.
//!
//! What is asked is compared with what was last applied, so a window the
//! user moved stays where it is, and a screen plugged back in takes Jarvis
//! back. The windows change on the main thread only. The main window changes
//! only while it is on screen: changing a hidden one that fills its screen
//! may show it (`SetWindowPlacement` on Windows). A change made meanwhile (by
//! voice, from the orb) applies when it comes back.

use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, DisplayMode, DisplaySettings, Event, EventEnvelope,
    ScreenInfo,
};
use parking_lot::Mutex;
use tauri::utils::config::WindowConfig;
use tauri::{AppHandle, LogicalSize, Manager, PhysicalSize, Runtime, WebviewWindow};
use tokio::sync::broadcast::{self, error::RecvError};
use tokio::sync::oneshot;
use tokio_util::sync::{CancellationToken, DropGuard};

use super::contract::HudSystem;
use super::names::{MAIN_WINDOW, ORB_WINDOW};
use super::placement::{self, OrbSize};
use super::system::SystemHud;
use crate::routing::Handler;

mod plan;
mod screen;
mod sizes;

use plan::{Plan, Step};
use screen::{Area, Reported, Screen};

/// Reads the settings « Affichage » in use.
type ReadSettings = Box<dyn Fn() -> DisplaySettings + Send + Sync>;

/// What the shell keeps of the display, in Tauri's state.
pub(crate) struct Display {
    settings: ReadSettings,
    applied: Mutex<Applied>,
    /// Stops the task that follows the settings, with the application.
    _follow: DropGuard,
}

/// What was last applied to the windows.
#[derive(Debug, Default)]
struct Applied {
    /// To the main window; `None` when Tauri refused a step: all of them are
    /// run again at the next occasion. A zoom the webview refuses is only
    /// logged by Tauri, and counts as applied.
    main: Option<Plan>,
    /// The screen the orb was placed on.
    orb: Option<Screen>,
    /// The orb's size when it was last seen resized.
    orb_size: Option<PhysicalSize<u32>>,
}

/// Where the main window is, when its settings may change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MainNow {
    /// Hidden or minimised: it must not change.
    Away,
    /// On a screen.
    Shown,
    /// Shown, but not where it may be: its screen is gone, or the system put
    /// it on another one.
    Lost,
}

/// Why the windows are looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cause {
    /// The settings changed, a window came on screen or the orb moved.
    Asked,
    /// The main window moved or changed size, which its own steps do too.
    MainMoved,
}

/// What must change in the windows.
#[derive(Debug, PartialEq)]
struct Changes {
    /// Whether the orb goes to the screen.
    orb: bool,
    /// What to do to the main window.
    main: Vec<Step>,
}

impl Applied {
    /// What must change for the windows to be as `plan` asks on `screen`,
    /// recorded as applied. Nothing is recorded for a main window that is
    /// away: it changes when it comes back.
    fn next(&mut self, screen: &Screen, plan: Plan, main: MainNow) -> Changes {
        let orb = self
            .orb
            .as_ref()
            .is_none_or(|before| (before.area, before.scale) != (screen.area, screen.scale));
        // A copy: the screen is kept to place the orb again.
        self.orb = Some(screen.clone());
        let before = match main {
            MainNow::Away => {
                return Changes {
                    orb,
                    main: Vec::new(),
                };
            }
            MainNow::Shown => self.main.as_ref(),
            MainNow::Lost => None,
        };
        let steps = plan.steps(before);
        self.main = Some(plan);
        Changes { orb, main: steps }
    }

    /// `now` as [`Self::next`] takes it after `cause`. A move of the main
    /// window changes it only for another plan, as when its screen is
    /// unplugged: its steps move it too, so running them again for a place
    /// the system refuses, or after a failure, would never end.
    fn seen_after(&self, cause: Cause, now: MainNow) -> MainNow {
        match (cause, now) {
            (Cause::MainMoved, _) if self.main.is_none() => MainNow::Away,
            (Cause::MainMoved, MainNow::Lost) => MainNow::Shown,
            (Cause::Asked | Cause::MainMoved, now) => now,
        }
    }

    /// Whether `size` is a new one for the orb, recorded as seen. On Linux
    /// tao tells of a resize at each move too: placing the orb at each would
    /// never end.
    fn orb_resizes(&mut self, size: PhysicalSize<u32>) -> bool {
        self.orb_size.replace(size) != Some(size)
    }
}

/// Makes the configuration's main window start as `settings` ask: it fills
/// the primary screen by itself, and [`start`] sets anything else.
pub(super) fn prepare(settings: &DisplaySettings, main: &mut WindowConfig) {
    if !starts_filled(settings) {
        main.fullscreen = false;
    }
}

/// Whether the window as configured already is what `settings` ask.
fn starts_filled(settings: &DisplaySettings) -> bool {
    settings.mode == DisplayMode::Fullscreen
        && settings.screen.is_none()
        && settings.resolution.is_none()
}

/// Places the windows as the settings ask, before either is shown by the
/// shell, then follows the settings on `events`. Called in the application's
/// setup, on the main thread.
pub(crate) fn start<R: Runtime>(
    app: &AppHandle<R>,
    settings: impl Fn() -> DisplaySettings + Send + Sync + 'static,
    events: broadcast::Receiver<EventEnvelope>,
) {
    let asked = settings();
    let mut applied = Applied::default();
    if let Some(screen) = screen_for(app, &asked, &read_screens(app)) {
        if let Some(main) = app.get_webview_window(MAIN_WINDOW) {
            let plan = Plan::of(&asked, &screen, configured_size(&main));
            if starts_filled(&asked) || run(&main, &plan.steps_at_start(), screen.scale) {
                applied.main = Some(plan);
            }
        }
        place_orb(app, &screen, OrbSize::Configured);
        applied.orb = Some(screen);
    } else {
        tracing::warn!("no screen to place the windows on");
    }

    let cancel = CancellationToken::new();
    let stopped = cancel.clone();
    let windows = app.clone();
    let following = follow(events, asked, move || {
        let app = windows.clone();
        if let Err(err) = windows.run_on_main_thread(move || settle(&app)) {
            tracing::debug!(error = %err, "the display cannot change: the application ends");
        }
    });
    tauri::async_runtime::spawn(async move {
        tokio::select! {
            () = stopped.cancelled() => {}
            () = following => {}
        }
    });
    app.manage(Display {
        settings: Box::new(settings),
        applied: Mutex::new(applied),
        _follow: cancel.drop_guard(),
    });
}

/// How the main window takes its screen now; full screen before the setup.
pub(crate) fn mode<R: Runtime>(app: &AppHandle<R>) -> DisplayMode {
    app.try_state::<Display>()
        .map_or_else(DisplayMode::default, |display| (display.settings)().mode)
}

/// Brings the windows to what the settings ask on the screens plugged in
/// now, if anything differs from what was last applied. On the main thread.
pub(super) fn settle<R: Runtime>(app: &AppHandle<R>) {
    settle_after(app, Cause::Asked);
}

/// Brings the main window, moved or resized, to the screen that stands in
/// for the one it was on, in a mode that covers a screen: no event says a
/// screen is unplugged, but the system then moves the windows it held. A
/// window in its frame stays where the user or the system puts it, and so
/// does any window under Wayland. On the main thread.
pub(super) fn main_moved<R: Runtime>(app: &AppHandle<R>) {
    if SystemHud::places_windows() && mode(app) != DisplayMode::Windowed {
        settle_after(app, Cause::MainMoved);
    }
}

fn settle_after<R: Runtime>(app: &AppHandle<R>, cause: Cause) {
    let Some(display) = app.try_state::<Display>() else {
        return;
    };
    let settings = (display.settings)();
    let screens = read_screens(app);
    let Some(screen) = screen_for(app, &settings, &screens) else {
        tracing::warn!("no screen to place the windows on");
        return;
    };
    let Some(main) = app.get_webview_window(MAIN_WINDOW) else {
        return;
    };
    let plan = Plan::of(&settings, &screen, configured_size(&main));
    // The user may take a framed window to any screen.
    let allowed = match settings.mode {
        DisplayMode::Windowed => screens.as_slice(),
        DisplayMode::Fullscreen | DisplayMode::Borderless => std::slice::from_ref(&screen),
    };
    let now = main_now(&main, allowed);
    // Recorded before the windows change, the lock released: a change sends
    // the window's own events, which may come back here before it returns.
    let changes = {
        let mut applied = display.applied.lock();
        let now = applied.seen_after(cause, now);
        applied.next(&screen, plan, now)
    };
    if changes.orb {
        place_orb(app, &screen, OrbSize::Current);
    }
    if !run(&main, &changes.main, screen.scale) {
        display.applied.lock().main = None;
    }
}

/// Puts the orb back in its corner when `size` is a new one, as
/// [`keep_orb_in_its_corner`] does. On the main thread.
pub(super) fn orb_resized<R: Runtime>(app: &AppHandle<R>, size: PhysicalSize<u32>) {
    let resizes = app
        .try_state::<Display>()
        .is_some_and(|display| display.applied.lock().orb_resizes(size));
    if resizes {
        keep_orb_in_its_corner(app);
    }
}

/// Puts the orb back in its corner after it was shown, hidden or resized,
/// where the system does not keep it there. On the main thread.
pub(super) fn keep_orb_in_its_corner<R: Runtime>(app: &AppHandle<R>) {
    if SystemHud::KEEPS_PLACES {
        return;
    }
    let screen = app
        .try_state::<Display>()
        .and_then(|display| display.applied.lock().orb.clone());
    if let Some(screen) = screen {
        place_orb(app, &screen, OrbSize::Current);
    }
}

/// The screen `settings` ask among `screens`. Where the system places the
/// windows, the one it put the main window on.
fn screen_for<R: Runtime>(
    app: &AppHandle<R>,
    settings: &DisplaySettings,
    screens: &[Screen],
) -> Option<Screen> {
    let given = if SystemHud::places_windows() {
        None
    } else {
        app.get_webview_window(MAIN_WINDOW)
            .and_then(|main| main.current_monitor().ok().flatten())
            .and_then(|monitor| {
                screens
                    .iter()
                    .find(|screen| screen.area.position == *monitor.position())
            })
    };
    given
        .or_else(|| screen::chosen(screens, settings.screen.as_deref()))
        .cloned()
}

/// Where `main` is, `allowed` being the screens it may be on. One that cannot
/// say, as under Wayland, counts as on one of them.
fn main_now<R: Runtime>(main: &WebviewWindow<R>, allowed: &[Screen]) -> MainNow {
    if !on_screen(main) {
        return MainNow::Away;
    }
    if !SystemHud::places_windows() {
        return MainNow::Shown;
    }
    let (Ok(position), Ok(size)) = (main.outer_position(), main.outer_size()) else {
        return MainNow::Shown;
    };
    let window = Area { position, size };
    if allowed.iter().any(|screen| screen.area.touches(window)) {
        MainNow::Shown
    } else {
        MainNow::Lost
    }
}

/// Whether `window` is shown and not minimised; `false` when it cannot say.
fn on_screen<R: Runtime>(window: &WebviewWindow<R>) -> bool {
    matches!(window.is_visible(), Ok(true)) && matches!(window.is_minimized(), Ok(false))
}

/// The size `window` is configured with, in logical pixels.
fn configured_size<R: Runtime>(window: &WebviewWindow<R>) -> LogicalSize<f64> {
    placement::configured(window).map_or_else(
        || LogicalSize::new(sizes::SMALLEST_PAGE.0, sizes::SMALLEST_PAGE.1),
        |config| LogicalSize::new(config.width, config.height),
    )
}

fn place_orb<R: Runtime>(app: &AppHandle<R>, screen: &Screen, size: OrbSize) {
    if let Some(orb) = app.get_webview_window(ORB_WINDOW) {
        placement::place(&orb, screen.work.into(), screen.scale, size);
    } else {
        tracing::warn!("the orb window is missing");
    }
}

/// The screens plugged in, on the main thread; none when the system cannot
/// say.
fn read_screens<R: Runtime>(app: &AppHandle<R>) -> Vec<Screen> {
    let read = || -> tauri::Result<Vec<Screen>> {
        let reported = app
            .available_monitors()?
            .iter()
            .map(Reported::from)
            .collect();
        let primary = app.primary_monitor()?.map(|monitor| *monitor.position());
        Ok(screen::identify(reported, primary))
    };
    read().unwrap_or_else(|err| {
        tracing::warn!(error = %err, "the screens cannot be read");
        Vec::new()
    })
}

/// Runs `steps` on `main`, for a screen of `scale`. A refused step is logged and the next ones still
/// run; `false` when there was one.
fn run<R: Runtime>(main: &WebviewWindow<R>, steps: &[Step], scale: f64) -> bool {
    let mut done = true;
    for step in steps {
        if let Err(err) = apply(main, *step, scale) {
            tracing::warn!(error = %err, ?step, "the main window could not change");
            done = false;
        }
    }
    done
}

fn apply<R: Runtime>(main: &WebviewWindow<R>, step: Step, scale: f64) -> tauri::Result<()> {
    match step {
        Step::LeaveFullScreen => {
            main.set_simple_fullscreen(false)?;
            main.unmaximize()
        }
        Step::Frame(framed) => SystemHud::set_frame(main, framed),
        Step::MoveTo(at) => main.set_position(SystemHud::position(at, scale)),
        Step::Resize(size) => main.set_size(size),
        Step::FillAt(at) => SystemHud::fill_screen_at(main, at, scale),
        Step::Zoom(zoom) => main.set_zoom(zoom),
    }
}

/// Calls `settle` each time the settings « Affichage » differ from the last
/// ones seen, `seen` first, until the bus closes; and after a lag, whose lost
/// events may have changed them: what was seen before it then says nothing.
async fn follow(
    mut events: broadcast::Receiver<EventEnvelope>,
    seen: DisplaySettings,
    settle: impl Fn() + Send,
) {
    let mut seen = Some(seen);
    loop {
        match events.recv().await {
            Ok(EventEnvelope {
                event: Event::SettingsChanged { settings },
                ..
            }) if seen.as_ref() != Some(&settings.display) => {
                seen = Some(settings.display);
                settle();
            }
            Ok(_) => {}
            Err(RecvError::Lagged(missed)) => {
                tracing::debug!(missed, "the display fell behind the bus");
                seen = None;
                settle();
            }
            Err(RecvError::Closed) => return,
        }
    }
}

/// `display.screens`, answered from the system at each call.
pub(crate) struct ScreenService {
    read: ReadScreens,
}

/// Asks for the screens, answered on the main thread.
type ReadScreens = Box<dyn Fn(oneshot::Sender<Vec<ScreenInfo>>) + Send + Sync>;

impl ScreenService {
    /// The service over the screens of `app`'s computer.
    pub(crate) fn new<R: Runtime>(app: &AppHandle<R>) -> Arc<Self> {
        let app = app.clone();
        Arc::new(Self {
            read: Box::new(move |answer| {
                let windows = app.clone();
                // Not run when the application ends: `answer` is dropped,
                // which the command reads as no answer.
                let asked = app.run_on_main_thread(move || {
                    if answer.send(describe_screens(&windows)).is_err() {
                        tracing::debug!("nobody waits for the screens anymore");
                    }
                });
                if let Err(err) = asked {
                    tracing::debug!(error = %err, "the screens cannot be read");
                }
            }),
        })
    }

    async fn screens(&self) -> Option<CommandOutcome> {
        let (answer, answered) = oneshot::channel();
        (self.read)(answer);
        let screens = answered.await.ok().filter(|screens| !screens.is_empty())?;
        Some(CommandOutcome::Screens {
            screens,
            placeable: SystemHud::places_windows(),
        })
    }
}

/// The screens plugged in and the one Jarvis takes, on the main thread.
fn describe_screens<R: Runtime>(app: &AppHandle<R>) -> Vec<ScreenInfo> {
    let screens = read_screens(app);
    let settings = app
        .try_state::<Display>()
        .map_or_default(|display| (display.settings)());
    let current = screen_for(app, &settings, &screens);
    screens
        .iter()
        .filter_map(|screen| sizes::describe(screen, Some(screen) == current.as_ref()))
        .collect()
}

#[async_trait]
impl Handler for Arc<ScreenService> {
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        if command != Command::DisplayScreens {
            return Err(command);
        }
        Ok(self
            .screens()
            .await
            .unwrap_or_else(|| CommandOutcome::Rejected {
                error: CommandError::Unavailable {
                    command: command.name().to_owned(),
                },
            }))
    }
}

#[cfg(test)]
mod tests;
