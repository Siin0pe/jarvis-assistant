//! A capturer over screens that exist only in memory, for the tests.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use tokio_util::sync::CancellationToken;

use crate::capture::{Capturer, Shot};
use crate::frame::{CaptureError, Frame};
use crate::screens::Display;

/// Screens whose pixels tell where they come from: red is the column, green
/// the row, blue the screen's place in the system's list.
#[derive(Debug)]
pub(crate) struct FakeScreens {
    displays: Vec<Display>,
    failure: Option<CaptureError>,
    behind_jarvis: Option<String>,
    captures: Arc<AtomicUsize>,
}

impl FakeScreens {
    /// The given screens.
    pub(crate) fn new(displays: Vec<Display>) -> Self {
        Self {
            displays,
            failure: None,
            behind_jarvis: None,
            captures: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// The three screens of a desk (`screens::tests::desk`).
    pub(crate) fn desk() -> Self {
        Self::new(crate::screens::tests::desk())
    }

    /// One primary screen of `width` by `height` pixels.
    pub(crate) fn one(width: u32, height: u32) -> Self {
        Self::new(vec![Display {
            id: "DISPLAY1".to_owned(),
            name: "Screen".to_owned(),
            x: 0,
            y: 0,
            width,
            height,
            primary: true,
            active: false,
        }])
    }

    /// Screens whose every capture fails with `failure`.
    pub(crate) fn failing(mut self, failure: CaptureError) -> Self {
        self.failure = Some(failure);
        self
    }

    /// Screens Jarvis hides, in front of `app`.
    pub(crate) fn hidden_by_jarvis(mut self, app: &str) -> Self {
        self.behind_jarvis = Some(app.to_owned());
        self
    }

    /// The count of captures taken, shared with the capturer.
    pub(crate) fn captures(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.captures)
    }

    /// The pixel the fake gives at `(x, y)` of the screen at `place` in the
    /// system's list.
    pub(crate) fn pixel(place: usize, x: u32, y: u32) -> [u8; 4] {
        let byte = |value: u32| u8::try_from(value % 256).unwrap_or(0);
        [
            byte(x),
            byte(y),
            u8::try_from(place).unwrap_or(u8::MAX),
            255,
        ]
    }
}

impl Capturer for FakeScreens {
    fn screens(&self) -> Result<Vec<Display>, CaptureError> {
        Ok(self.displays.clone())
    }

    fn capture(&self, screen: &Display, _cancel: &CancellationToken) -> Result<Shot, CaptureError> {
        self.captures.fetch_add(1, Ordering::SeqCst);
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        let place = self
            .displays
            .iter()
            .position(|display| display.id == screen.id)
            .ok_or_else(|| CaptureError::Capture(format!("no screen {}", screen.id)))?;
        let mut pixels = Vec::new();
        for y in 0..screen.height {
            for x in 0..screen.width {
                pixels.extend_from_slice(&Self::pixel(place, x, y));
            }
        }
        Ok(Shot {
            frame: Frame::new(screen.width, screen.height, pixels)?,
            behind_jarvis: self.behind_jarvis.clone(),
        })
    }
}
