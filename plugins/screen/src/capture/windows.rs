//! Windows screen capture, through Windows Graphics Capture (`windows-capture`,
//! MIT): one frame of the chosen monitor, or of the window Jarvis's own hides
//! there, then the plugin cuts the requested zone out of it. The monitors,
//! their names and their places on the desktop come from `display-info`
//! (Apache-2.0), which reads them with `GetMonitorInfoW` and
//! `EnumDisplaySettingsW`, so the plugin keeps no `unsafe` of its own.

use std::sync::mpsc::{RecvTimeoutError, SyncSender, sync_channel};
use std::time::{Duration, Instant};

use display_info::DisplayInfo;
use jarvis_desktop::open_windows;
use tokio_util::sync::CancellationToken;
use windows_capture::capture::{CaptureControl, Context, GraphicsCaptureApiHandler};
use windows_capture::frame::Frame as CapturedFrame;
use windows_capture::graphics_capture_api::InternalCaptureControl;
use windows_capture::monitor::Monitor;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
    GraphicsCaptureItemType, MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
};
use windows_capture::window::Window;

use super::behind::{hidden_by_jarvis, screen_before_jarvis};
use super::ports::{Capturer, Shot};
use crate::frame::{CaptureError, Frame};
use crate::screens::Display;

/// The 30 s a tool gets (§6.2): a capture that has sent no frame by then is
/// given up.
const CAPTURE_LIMIT: Duration = Duration::from_secs(30);

/// How long the window behind Jarvis's has to give its frame, proposed: a
/// frame comes within a few of the screen's refreshes, and a program that
/// draws nothing while it is hidden leaves the screen itself to capture.
const HIDDEN_LIMIT: Duration = Duration::from_secs(2);

/// How often the wait looks at the call's cancel token. Short enough that a
/// « stop » frees the capture thread and its frame well within the 200 ms a
/// turn interruption gets (§6.2).
const CANCEL_POLL: Duration = Duration::from_millis(100);

/// Windows' capturer.
#[derive(Debug)]
pub(crate) struct SystemCapturer;

impl Capturer for SystemCapturer {
    fn screens(&self) -> Result<Vec<Display>, CaptureError> {
        let displays = DisplayInfo::all().map_err(|err| CaptureError::Capture(err.to_string()))?;
        // The monitor holding most of the foreground window, or of the one
        // used before it when it is Jarvis's; none when no window has the
        // focus (the desktop, a locked session).
        let active = Window::foreground().ok().and_then(|window| {
            let focused = window.as_raw_hwnd().addr();
            screen_before_jarvis(&open_windows().unwrap_or_default(), focused)
                .or_else(|| Some(window.monitor()?.as_raw_hmonitor().addr()))
        });
        Ok(displays
            .into_iter()
            .map(|display| Display {
                active: active == Some(display.raw_handle.0.addr()),
                name: if display.friendly_name.trim().is_empty() {
                    display.name.clone()
                } else {
                    display.friendly_name
                },
                id: display.name,
                x: display.x,
                y: display.y,
                width: display.width,
                height: display.height,
                primary: display.is_primary,
            })
            .collect())
    }

    fn capture(&self, screen: &Display, cancel: &CancellationToken) -> Result<Shot, CaptureError> {
        if cancel.is_cancelled() {
            return Err(CaptureError::Cancelled);
        }
        // Found again by its system name: a screen unplugged since the list
        // is an error, never another screen.
        let display = DisplayInfo::from_name(&screen.id)
            .map_err(|err| CaptureError::Capture(format!("{}: {err}", screen.id)))?;
        let monitor = Monitor::from_raw_hmonitor(display.raw_handle.0);
        let windows = open_windows().unwrap_or_default();
        if let Some(hidden) = hidden_by_jarvis(&windows, display.raw_handle.0.addr()) {
            // A number the system reads as a handle, never an address read.
            let window = Window::from_raw_hwnd(std::ptr::without_provenance_mut(hidden.id));
            match one_frame(window, HIDDEN_LIMIT, cancel) {
                Ok(frame) => {
                    return Ok(Shot {
                        frame,
                        behind_jarvis: Some(hidden.app.as_str().to_owned()),
                    });
                }
                Err(CaptureError::Cancelled) => return Err(CaptureError::Cancelled),
                // Closed meanwhile, or it draws nothing while hidden.
                Err(_) => {}
            }
        }
        Ok(Shot {
            frame: one_frame(monitor, CAPTURE_LIMIT, cancel)?,
            behind_jarvis: None,
        })
    }
}

/// The first frame of `item`, a monitor or a window, waited for at most
/// `limit`.
fn one_frame<Item>(
    item: Item,
    limit: Duration,
    cancel: &CancellationToken,
) -> Result<Frame, CaptureError>
where
    Item: TryInto<GraphicsCaptureItemType> + Send + 'static,
{
    let (sender, receiver) = sync_channel(1);
    let settings = Settings::new(
        item,
        CursorCaptureSettings::Default,
        DrawBorderSettings::Default,
        SecondaryWindowSettings::Default,
        MinimumUpdateIntervalSettings::Default,
        DirtyRegionSettings::Default,
        ColorFormat::Rgba8,
        sender,
    );
    let control = OneFrame::start_free_threaded(settings)
        .map_err(|err| CaptureError::Capture(err.to_string()))?;
    let deadline = Instant::now() + limit;
    loop {
        let waited = deadline
            .saturating_duration_since(Instant::now())
            .min(CANCEL_POLL);
        match receiver.recv_timeout(waited) {
            Ok(Ok(frame)) => {
                join(control)?;
                return Ok(frame);
            }
            Ok(Err(err)) => {
                join(control)?;
                return Err(err);
            }
            Err(RecvTimeoutError::Timeout) if cancel.is_cancelled() => {
                control
                    .stop()
                    .map_err(|err| CaptureError::Capture(err.to_string()))?;
                return Err(CaptureError::Cancelled);
            }
            Err(RecvTimeoutError::Timeout) if Instant::now() >= deadline => {
                control
                    .stop()
                    .map_err(|err| CaptureError::Capture(err.to_string()))?;
                return Err(CaptureError::Capture(format!(
                    "no frame arrived within {} s",
                    limit.as_secs()
                )));
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                join(control)?;
                return Err(CaptureError::Capture(
                    "the capture stopped before a frame arrived".to_owned(),
                ));
            }
        }
    }
}

/// Waits for the capture thread and keeps its error if it failed.
fn join(control: CaptureControl<OneFrame, String>) -> Result<(), CaptureError> {
    control
        .wait()
        .map_err(|err| CaptureError::Capture(err.to_string()))
}

/// The capture of one frame: the first frame is read, sent, and the capture
/// stops.
struct OneFrame {
    sender: SyncSender<Result<Frame, CaptureError>>,
}

impl GraphicsCaptureApiHandler for OneFrame {
    type Flags = SyncSender<Result<Frame, CaptureError>>;
    type Error = String;

    fn new(context: Context<Self::Flags>) -> Result<Self, Self::Error> {
        Ok(Self {
            sender: context.flags,
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut CapturedFrame<'_>,
        control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        let result = read_frame(frame);
        let sent = self.sender.send(result);
        control.stop();
        sent.map_err(|_receiver_gone| "the caller stopped waiting for the image".to_owned())
    }
}

/// Reads a captured frame as RGBA pixels.
fn read_frame(frame: &mut CapturedFrame<'_>) -> Result<Frame, CaptureError> {
    let (width, height) = (frame.width(), frame.height());
    let buffer = frame
        .buffer()
        .map_err(|err| CaptureError::Capture(err.to_string()))?;
    let mut pixels = Vec::new();
    let bytes = buffer.as_nopadding_buffer(&mut pixels);
    Frame::new(width, height, bytes.to_vec())
}
