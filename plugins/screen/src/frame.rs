//! A captured screen in RGBA, the rectangle cut out of it, and why a capture
//! can fail.

/// Why a screen capture failed.
#[expect(
    dead_code,
    reason = "each system builds only its own refusal: `Unavailable` where there is no capture, `Cancelled` on Windows alone; the other is dead there"
)]
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum CaptureError {
    /// The system has no screen capture implementation yet. Built where a
    /// system can refuse its capture.
    #[error("screen capture is unavailable on this system: {0}")]
    Unavailable(&'static str),
    /// The system's capture failed.
    #[error("the screen could not be captured: {0}")]
    Capture(String),
    /// The call was cancelled while the capture waited for a frame. Windows'
    /// capture waits for one; the other systems refuse before that.
    #[error("the capture was cancelled")]
    Cancelled,
    /// The frame could not be turned into a PNG image.
    #[error("the image could not be encoded: {0}")]
    Encode(String),
}

/// A screen capture: `width * height` RGBA pixels, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Frame {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Frame {
    /// Builds a frame, checking that `pixels` holds one RGBA value per pixel.
    ///
    /// # Errors
    ///
    /// [`CaptureError::Capture`] when the pixel count does not match
    /// `width * height`.
    pub(crate) fn new(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self, CaptureError> {
        let expected = usize::try_from(width)
            .ok()
            .and_then(|width| {
                usize::try_from(height)
                    .ok()
                    .and_then(|height| width.checked_mul(height))
            })
            .and_then(|pixels| pixels.checked_mul(4));
        if expected != Some(pixels.len()) {
            return Err(CaptureError::Capture(format!(
                "a {width}x{height} frame needs {width}x{height} RGBA pixels, got {} bytes",
                pixels.len()
            )));
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    /// The frame's width, in pixels.
    #[must_use]
    pub(crate) const fn width(&self) -> u32 {
        self.width
    }

    /// The frame's height, in pixels.
    #[must_use]
    pub(crate) const fn height(&self) -> u32 {
        self.height
    }

    /// The frame's width, height and RGBA pixels.
    #[must_use]
    pub(crate) fn into_parts(self) -> (u32, u32, Vec<u8>) {
        (self.width, self.height, self.pixels)
    }

    /// Cuts `rect` out of the frame; the frame itself when the rectangle
    /// covers everything.
    ///
    /// # Errors
    ///
    /// [`CaptureError::Capture`] when the rectangle does not fit the frame;
    /// the zone checks that before this call.
    pub(crate) fn crop(self, rect: Rect) -> Result<Self, CaptureError> {
        if rect.x == 0 && rect.y == 0 && rect.width == self.width && rect.height == self.height {
            return Ok(self);
        }
        let fits = matches!(
            (
                rect.x.checked_add(rect.width),
                rect.y.checked_add(rect.height)
            ),
            (Some(right), Some(bottom)) if right <= self.width && bottom <= self.height
        );
        if !fits {
            return Err(CaptureError::Capture(format!(
                "the zone ({}, {}) {}x{} does not fit the {}x{} frame",
                rect.x, rect.y, rect.width, rect.height, self.width, self.height
            )));
        }
        let row = usize::try_from(rect.width)
            .ok()
            .and_then(|width| width.checked_mul(4))
            .ok_or_else(|| CaptureError::Capture("the zone is too wide".to_owned()))?;
        let height = usize::try_from(rect.height)
            .map_err(|_int_too_big| CaptureError::Capture("the zone is too tall".to_owned()))?;
        let row_width = usize::try_from(self.width)
            .map_err(|_int_too_big| CaptureError::Capture("the frame is too wide".to_owned()))?;
        let mut pixels = Vec::with_capacity(row.saturating_mul(height));
        for y in rect.y..rect.y.saturating_add(rect.height) {
            let row_index = usize::try_from(y).map_err(|_int_too_big| {
                CaptureError::Capture("the frame is too tall".to_owned())
            })?;
            let column = usize::try_from(rect.x).map_err(|_int_too_big| {
                CaptureError::Capture("the frame is too wide".to_owned())
            })?;
            let start = row_index.saturating_mul(row_width).saturating_add(column);
            let start = start.saturating_mul(4);
            let end = start.saturating_add(row);
            let row_pixels = self.pixels.get(start..end).ok_or_else(|| {
                CaptureError::Capture(format!(
                    "the zone ({}, {}) {}x{} does not fit the {}x{} frame",
                    rect.x, rect.y, rect.width, rect.height, self.width, self.height
                ))
            })?;
            pixels.extend_from_slice(row_pixels);
        }
        Self::new(rect.width, rect.height, pixels)
    }
}

/// A rectangle in pixels: its top-left corner, then its width and height.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rect {
    /// Left edge, from the screen's left edge.
    pub(crate) x: u32,
    /// Top edge, from the screen's top edge.
    pub(crate) y: u32,
    /// Width in pixels.
    pub(crate) width: u32,
    /// Height in pixels.
    pub(crate) height: u32,
}

#[cfg(test)]
mod tests {
    use super::{Frame, Rect};

    /// A 3x2 screen, each pixel's red channel telling its position.
    fn screen() -> Frame {
        let mut pixels = Vec::new();
        for y in 0..2u8 {
            for x in 0..3u8 {
                pixels.extend_from_slice(&[x * 10 + y, 0, 0, 255]);
            }
        }
        Frame::new(3, 2, pixels).expect("a frame")
    }

    #[test]
    fn a_frame_needs_one_rgba_value_per_pixel() {
        let err = Frame::new(2, 2, vec![0; 3]).expect_err("a short frame");
        assert!(err.to_string().contains("2x2"), "{err}");
    }

    #[test]
    fn a_rectangle_is_cut_row_by_row() {
        let cropped = screen()
            .crop(Rect {
                x: 1,
                y: 1,
                width: 2,
                height: 1,
            })
            .expect("a zone inside the frame");
        let (width, height, pixels) = cropped.into_parts();
        assert_eq!((width, height), (2, 1));
        assert_eq!(pixels, [11, 0, 0, 255, 21, 0, 0, 255]);
    }

    #[test]
    fn the_whole_frame_is_kept_as_it_is() {
        let frame = screen();
        let cropped = frame
            .clone()
            .crop(Rect {
                x: 0,
                y: 0,
                width: 3,
                height: 2,
            })
            .expect("the whole frame");
        assert_eq!(cropped, frame);
    }

    #[test]
    fn a_rectangle_that_leaves_the_frame_is_refused() {
        let err = screen()
            .crop(Rect {
                x: 2,
                y: 0,
                width: 2,
                height: 1,
            })
            .expect_err("a zone too wide");
        assert!(err.to_string().contains("does not fit"), "{err}");
    }
}
