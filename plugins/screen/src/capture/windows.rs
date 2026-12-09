//! Windows screen capture, through Windows Graphics Capture (`windows-capture`,
//! MIT): one frame of the primary monitor, then the plugin cuts the requested
//! zone out of it.

use std::sync::mpsc::{RecvTimeoutError, SyncSender, sync_channel};
use std::time::Duration;

use windows_capture::capture::{CaptureControl, Context, GraphicsCaptureApiHandler};
use windows_capture::frame::Frame as CapturedFrame;
use windows_capture::graphics_capture_api::InternalCaptureControl;
use windows_capture::monitor::Monitor;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
    MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
};

use super::ports::Capturer;
use crate::frame::{CaptureError, Frame};

/// The 30 s a tool gets (§6.2): a capture that has sent no frame by then is
/// given up.
const CAPTURE_LIMIT: Duration = Duration::from_secs(30);

/// Windows' capturer.
#[derive(Debug)]
pub(crate) struct SystemCapturer;

impl Capturer for SystemCapturer {
    fn capture(&self) -> Result<Frame, CaptureError> {
        let monitor = Monitor::primary().map_err(|err| CaptureError::Capture(err.to_string()))?;
        let (sender, receiver) = sync_channel(1);
        let settings = Settings::new(
            monitor,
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
        match receiver.recv_timeout(CAPTURE_LIMIT) {
            Ok(Ok(frame)) => {
                join(control)?;
                Ok(frame)
            }
            Ok(Err(err)) => {
                join(control)?;
                Err(err)
            }
            Err(RecvTimeoutError::Timeout) => {
                control
                    .stop()
                    .map_err(|err| CaptureError::Capture(err.to_string()))?;
                Err(CaptureError::Capture(
                    "no frame arrived within 30 s".to_owned(),
                ))
            }
            Err(RecvTimeoutError::Disconnected) => {
                join(control)?;
                Err(CaptureError::Capture(
                    "the capture stopped before a frame arrived".to_owned(),
                ))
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
