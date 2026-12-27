//! A captured frame as a PNG image, the image content MCP carries.

use std::io::Cursor;

use crate::frame::{CaptureError, Frame};

/// Encodes `frame` as a PNG.
///
/// # Errors
///
/// [`CaptureError::Encode`] when the pixels and the frame's size disagree, or
/// when the encoder refuses them.
pub(crate) fn encode(frame: Frame) -> Result<Vec<u8>, CaptureError> {
    let (width, height, pixels) = frame.into_parts();
    let mut png = Cursor::new(Vec::new());
    {
        let mut encoder = png::Encoder::new(&mut png, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|err| CaptureError::Encode(err.to_string()))?;
        writer
            .write_image_data(&pixels)
            .map_err(|err| CaptureError::Encode(err.to_string()))?;
        writer
            .finish()
            .map_err(|err| CaptureError::Encode(err.to_string()))?;
    }
    Ok(png.into_inner())
}

/// The size and RGBA pixels of an encoded PNG, as the tests read it.
#[cfg(test)]
pub(crate) fn decode(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut reader = png::Decoder::new(Cursor::new(bytes))
        .read_info()
        .expect("a PNG header");
    let size = reader.output_buffer_size().expect("a readable image size");
    let mut pixels = vec![0; size];
    let info = reader.next_frame(&mut pixels).expect("the PNG's pixels");
    pixels.truncate(info.buffer_size());
    (info.width, info.height, pixels)
}

#[cfg(test)]
mod tests {
    use super::{Frame, decode, encode};

    #[test]
    fn a_frame_becomes_a_png_of_its_size() {
        let frame = Frame::new(2, 1, vec![1, 2, 3, 4, 5, 6, 7, 8]).expect("a frame");
        let bytes = encode(frame).expect("a PNG");
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let (width, height, pixels) = decode(&bytes);
        assert_eq!((width, height), (2, 1));
        assert_eq!(pixels, vec![1, 2, 3, 4, 5, 6, 7, 8]);
    }
}
