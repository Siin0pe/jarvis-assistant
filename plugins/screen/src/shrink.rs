//! A capture made small enough for the vision projector to read quickly, and
//! large enough for its text to stay readable.
//!
//! The projector turns each square of [`TOKEN_EDGE`] pixels into one visual
//! token, and on the processor its time grows with that count: a 1920x1080
//! capture is about 2,000 tokens. A look spends at most [`LOOK_TOKENS`],
//! shared between the screens it captures, and never fewer than
//! [`SCREEN_TOKENS_MIN`] per screen. A capture already within its share is
//! sent as it is.
//!
//! Sources: Qwen3.5's and Qwen3-VL's `preprocessor_config.json`
//! (`patch_size` 16, `merge_size` 2: one token per 32x32 pixels), and the
//! Qwen3-VL README, « the number of visual tokens of a single image to
//! 256-1280 (32× spatial compression) », with
//! `size = {"longest_edge": 1280*32*32, "shortest_edge": 256*32*32}`.

use crate::frame::{CaptureError, Frame};

/// The side, in pixels, of the square one visual token stands for: 16-pixel
/// patches merged two by two.
pub(crate) const TOKEN_EDGE: u32 = 32;

/// The visual tokens one look spends, all its screens together: the top of
/// the Qwen3-VL README's range for one image.
pub(crate) const LOOK_TOKENS: u32 = 1280;

/// The fewest visual tokens one screen gets, however many are captured: the
/// bottom of the Qwen3-VL README's range for one image.
pub(crate) const SCREEN_TOKENS_MIN: u32 = 256;

/// The tokens each screen of a look of `screens` screens may spend.
#[must_use]
pub(crate) fn share(screens: usize) -> u32 {
    let screens = u32::try_from(screens.max(1)).unwrap_or(u32::MAX);
    (LOOK_TOKENS / screens).max(SCREEN_TOKENS_MIN)
}

/// The size `width` by `height` is sent at for `tokens` visual tokens: itself
/// when it fits, otherwise the same shape in whole tokens, so the projector
/// resizes it no further.
#[must_use]
pub(crate) fn size_for(width: u32, height: u32, tokens: u32) -> (u32, u32) {
    let edge = u64::from(TOKEN_EDGE);
    let (wide, high, budget) = (u64::from(width), u64::from(height), u64::from(tokens));
    if wide == 0 || high == 0 || wide.saturating_mul(high) <= budget.saturating_mul(edge * edge) {
        return (width, height);
    }
    // Columns of tokens: the root of `budget` scaled by the shape, so that
    // columns × rows stays within the budget and the shape is kept.
    let most_columns = (wide / edge).max(1);
    let columns = (budget.saturating_mul(wide) / high)
        .isqrt()
        .clamp(1, most_columns);
    let most_rows = (high / edge).max(1);
    let rows = (columns.saturating_mul(high) / wide)
        .min(budget / columns)
        .clamp(1, most_rows);
    // A strip one token high keeps only the columns its budget pays for.
    let columns = columns.min(budget / rows).max(1);
    let sent = |tiles: u64, full: u32| {
        u32::try_from(tiles.saturating_mul(edge))
            .unwrap_or(full)
            .min(full)
    };
    (sent(columns, width), sent(rows, height))
}

/// `frame` brought within `tokens` visual tokens.
///
/// Each pixel sent is the mean of the block of the capture it covers, so a
/// thin stroke of text fades instead of vanishing.
///
/// # Errors
///
/// [`CaptureError::Capture`] when the frame's size does not fit in memory
/// indices.
pub(crate) fn fit(frame: Frame, tokens: u32) -> Result<Frame, CaptureError> {
    let (width, height) = size_for(frame.width(), frame.height(), tokens);
    if (width, height) == (frame.width(), frame.height()) {
        return Ok(frame);
    }
    let (from_width, from_height, pixels) = frame.into_parts();
    let index = |value: u32| {
        usize::try_from(value)
            .map_err(|_int_too_big| CaptureError::Capture("the capture is too large".to_owned()))
    };
    let (from_w, from_h, to_w, to_h) = (
        index(from_width)?,
        index(from_height)?,
        index(width)?,
        index(height)?,
    );
    let mut shrunk = Vec::with_capacity(to_w.saturating_mul(to_h).saturating_mul(4));
    for row in 0..to_h {
        let (top, bottom) = span(row, to_h, from_h);
        for column in 0..to_w {
            let (left, right) = span(column, to_w, from_w);
            let mut sums = [0_u64; 4];
            for y in top..bottom {
                let start = y
                    .saturating_mul(from_w)
                    .saturating_add(left)
                    .saturating_mul(4);
                let end = y
                    .saturating_mul(from_w)
                    .saturating_add(right)
                    .saturating_mul(4);
                let line = pixels.get(start..end).ok_or_else(|| {
                    CaptureError::Capture("the capture's pixels do not match its size".to_owned())
                })?;
                for pixel in line.as_chunks::<4>().0 {
                    for (sum, channel) in sums.iter_mut().zip(pixel) {
                        *sum = sum.saturating_add(u64::from(*channel));
                    }
                }
            }
            let count = u64::try_from((bottom - top).saturating_mul(right - left))
                .unwrap_or(u64::MAX)
                .max(1);
            for sum in sums {
                // A mean of bytes is a byte.
                shrunk.push(u8::try_from(sum / count).unwrap_or(u8::MAX));
            }
        }
    }
    Frame::new(width, height, shrunk)
}

/// The source pixels `[start, end)` that sent pixel `at` of `to` covers, on
/// a side of `from` pixels; never empty, since `to <= from`.
fn span(at: usize, to: usize, from: usize) -> (usize, usize) {
    let start = at.saturating_mul(from) / to;
    let end = (at.saturating_add(1).saturating_mul(from) / to).max(start.saturating_add(1));
    (start, end.min(from))
}

#[cfg(test)]
mod tests {
    use super::{Frame, LOOK_TOKENS, SCREEN_TOKENS_MIN, TOKEN_EDGE, fit, share, size_for};

    #[test]
    fn one_screen_gets_the_whole_budget_and_three_share_it() {
        assert_eq!(share(1), LOOK_TOKENS);
        assert_eq!(share(3), 426);
        assert_eq!(share(0), LOOK_TOKENS);
        // Past five screens, each keeps the readable floor.
        assert_eq!(share(8), SCREEN_TOKENS_MIN);
    }

    #[test]
    fn a_full_hd_screen_is_sent_in_whole_tokens_within_the_budget() {
        let (width, height) = size_for(1920, 1080, LOOK_TOKENS);
        assert_eq!((width, height), (1504, 832));
        assert_eq!(width % TOKEN_EDGE, 0);
        assert_eq!(height % TOKEN_EDGE, 0);
        assert!((width / TOKEN_EDGE) * (height / TOKEN_EDGE) <= LOOK_TOKENS);
    }

    #[test]
    fn three_screens_each_keep_their_shape_within_their_share() {
        let tokens = share(3);
        for (screen, sent) in [
            ((1920, 1080), (864, 480)),
            ((1080, 1920), (480, 832)),
            ((2560, 1440), (864, 480)),
        ] {
            let (width, height) = size_for(screen.0, screen.1, tokens);
            assert_eq!((width, height), sent, "{screen:?}");
            assert!((width / TOKEN_EDGE) * (height / TOKEN_EDGE) <= tokens);
        }
    }

    #[test]
    fn a_capture_within_its_share_is_kept_as_it_is() {
        assert_eq!(size_for(800, 600, LOOK_TOKENS), (800, 600));
        assert_eq!(size_for(1, 1, SCREEN_TOKENS_MIN), (1, 1));
    }

    #[test]
    fn a_very_long_strip_keeps_at_least_one_token_each_way() {
        let (width, height) = size_for(100_000, 40, SCREEN_TOKENS_MIN);
        assert_eq!(height, 32);
        assert_eq!(width, SCREEN_TOKENS_MIN * TOKEN_EDGE);
    }

    #[test]
    fn each_pixel_sent_is_the_mean_of_its_block() {
        // 128x64: left half black, right half white, one token's budget per
        // 32x32 block allowed for 2 tokens: the frame becomes 64x32.
        let mut pixels = Vec::new();
        for _y in 0..64 {
            for x in 0..128 {
                let value = if x < 64 { 0 } else { 200 };
                pixels.extend_from_slice(&[value, value, value, 255]);
            }
        }
        let frame = Frame::new(128, 64, pixels).expect("a frame");
        let shrunk = fit(frame, 2).expect("a smaller frame");
        let (width, height, pixels) = shrunk.into_parts();
        assert_eq!((width, height), (64, 32));
        assert_eq!(pixels[..4], [0, 0, 0, 255]);
        let last = pixels.len() - 4;
        assert_eq!(pixels[last..], [200, 200, 200, 255]);
    }

    #[test]
    fn a_thin_line_fades_instead_of_vanishing() {
        // A one-pixel white column in a black 64x64 frame, halved.
        let mut pixels = Vec::new();
        for _y in 0..64 {
            for x in 0..64 {
                let value = if x == 1 { 255 } else { 0 };
                pixels.extend_from_slice(&[value, value, value, 255]);
            }
        }
        let frame = Frame::new(64, 64, pixels).expect("a frame");
        let (width, _height, pixels) = fit(frame, 1).expect("a smaller frame").into_parts();
        assert_eq!(width, 32);
        // The first sent pixel covers columns 0 and 1: half the line's light.
        assert_eq!(pixels[0], 127);
    }

    #[test]
    fn a_frame_within_its_share_is_returned_untouched() {
        let frame = Frame::new(2, 2, vec![9; 16]).expect("a frame");
        assert_eq!(fit(frame.clone(), 1), Ok(frame));
    }
}
