//! An image file, as the model server can read it.
//!
//! llama-server reads PNG and JPEG with every build; a WebP only with a build
//! that has a video decoder (`tools/mtmd/mtmd-helper.cpp`, b13098). The other
//! kinds are turned into one of these, and so is a PNG or a JPEG: the server
//! decodes a picture whole before it makes it smaller, whatever its size.

use std::io::Cursor;
use std::path::Path;

use image::imageops::FilterType;
use image::{
    DynamicImage, ImageBuffer, ImageDecoder as _, ImageError, ImageFormat, ImageReader,
    ImageResult, Limits, LumaA, Pixel, Rgba,
};
use parking_lot::Mutex;

use crate::error::FilesError;

/// The most pixels an image keeps: 1,280 visual tokens of
/// 32x32 pixels, the most the vision projector reads (`--image-max-tokens`,
/// `docs/rules/numbers.md`). More would only make it heavier.
const PIXELS_MAX: u32 = 1_280 * 32 * 32;

/// The most memory a decoded image takes, 256 MiB (proposed), half of the
/// library's default: 89 million pixels in three colours. A file of a few
/// hundred KiB may hold more, beside a model that fills the machine.
const DECODED_MAX_BYTES: u64 = 256 * 1024 * 1024;

/// The widest image opened (proposed): a JPEG's own limit. The library brings
/// the height down first, at 16 bytes a pixel: a line of 200 million pixels, a
/// PNG of 200 KB, would take 3 GB there.
const WIDTH_MAX: u32 = 65_535;

/// Held while an image is decoded: the core asks for several files at once
/// (ADR-0168), and one image takes up to 575 MB. Opening and reading the file
/// stay outside, so a network drive that hangs holds back no other file.
static DECODING: Mutex<()> = Mutex::new(());

/// An image for the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Its kind, `image/png` or `image/jpeg`.
    pub mime_type: &'static str,
    /// The image as a file of that kind.
    pub bytes: Vec<u8>,
}

/// The heaviest PNG sent, 1 MiB (proposed). A result stays in the
/// conversation and its history: past it the image goes as a JPEG, some
/// hundreds of KiB for the same pixels. A drawing or a page of text, which a
/// JPEG blurs, stays under it as a PNG.
const PNG_MAX_BYTES: usize = 1024 * 1024;

/// The image in `bytes`, read at `path`: a PNG, a JPEG, a WebP or a
/// BMP, upright, on white where it is transparent, and
/// within [`PIXELS_MAX`]. The bytes say which it is, never the name.
///
/// # Errors
///
/// [`FilesError::NotShown`] for another kind of image,
/// [`FilesError::TooManyPixels`] past [`DECODED_MAX_BYTES`] or [`WIDTH_MAX`],
/// [`FilesError::Damaged`] for one that cannot be decoded, and
/// [`FilesError::NotText`] when it is no image at all.
pub(crate) fn picture(path: &Path, bytes: Vec<u8>) -> Result<Picture, FilesError> {
    let Some(kind) = infer::get(&bytes)
        .filter(|kind| kind.matcher_type() == infer::MatcherType::Image)
        .map(|kind| kind.mime_type())
    else {
        return Err(FilesError::NotText(path.to_owned()));
    };
    let format = match kind {
        "image/png" => ImageFormat::Png,
        "image/jpeg" => ImageFormat::Jpeg,
        "image/webp" => ImageFormat::WebP,
        "image/bmp" => ImageFormat::Bmp,
        _ => {
            return Err(FilesError::NotShown {
                path: path.to_owned(),
                kind,
            });
        }
    };
    let _one = DECODING.lock();
    decoded(bytes, format)
        .and_then(|image| encoded(&image))
        .map_err(|source| match (source, format) {
            // A BMP is told by its first two letters, « BM »: a text in an
            // old encoding may start with them.
            (_, ImageFormat::Bmp) => FilesError::NotText(path.to_owned()),
            (ImageError::Limits(_), _) => FilesError::TooManyPixels(path.to_owned()),
            (source, _) => FilesError::Damaged {
                path: path.to_owned(),
                source,
            },
        })
}

/// The image of `bytes` as the model is given it. Made smaller before it is
/// turned or converted, so no second one is held whole (but for one in 16 bits
/// with transparency, brought to 8).
fn decoded(bytes: Vec<u8>, format: ImageFormat) -> ImageResult<DynamicImage> {
    let mut limits = Limits::default();
    limits.max_alloc = Some(DECODED_MAX_BYTES);
    limits.max_image_width = Some(WIDTH_MAX);
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder()?;
    // As `ImageReader::decode` does: a decoder does not check its own output.
    limits.reserve(decoder.total_bytes())?;
    let orientation = decoder.orientation()?;
    let mut image = fitted(on_white(DynamicImage::from_decoder(decoder)?));
    image.apply_orientation(orientation);
    Ok(image.into_rgb8().into())
}

/// `image` on a white page: the server drops transparency, which would leave
/// a drawing on whatever colour its transparent pixels hold, often black.
/// Done before the size, so that hidden colour is never mixed in the edges,
/// and in place: `imageops::overlay` needs a white image as large.
fn on_white(image: DynamicImage) -> DynamicImage {
    match image {
        DynamicImage::ImageLumaA8(grey) => whitened(grey, LumaA([u8::MAX; 2])).into(),
        image if image.has_alpha() => whitened(image.into_rgba8(), Rgba([u8::MAX; 4])).into(),
        image => image,
    }
}

/// `image` with each of its pixels laid over the pixel `white`.
fn whitened<P: Pixel<Subpixel = u8>>(
    mut image: ImageBuffer<P, Vec<u8>>,
    white: P,
) -> ImageBuffer<P, Vec<u8>> {
    for pixel in image.pixels_mut() {
        let mut page = white;
        page.blend(pixel);
        *pixel = page;
    }
    image
}

/// `image` brought within [`PIXELS_MAX`], its shape kept.
fn fitted(image: DynamicImage) -> DynamicImage {
    let (width, height) = (u64::from(image.width()), u64::from(image.height()));
    let most = u64::from(PIXELS_MAX);
    if width * height <= most {
        return image;
    }
    // The widest that fits: width² × height / width within the bound. A line
    // of a million pixels is brought within it by its width alone.
    let wide = (most * width / height).isqrt().clamp(1, width.min(most));
    let high = (wide * height / width).clamp(1, most / wide);
    let side = |pixels: u64| u32::try_from(pixels).unwrap_or(u32::MAX);
    image.resize_exact(side(wide), side(high), FilterType::Triangle)
}

/// `image` as a PNG, or as a JPEG when that is too heavy.
fn encoded(image: &DynamicImage) -> ImageResult<Picture> {
    let written = |format| {
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, format)?;
        ImageResult::Ok(bytes.into_inner())
    };
    let png = written(ImageFormat::Png)?;
    if png.len() <= PNG_MAX_BYTES {
        return Ok(Picture {
            mime_type: "image/png",
            bytes: png,
        });
    }
    Ok(Picture {
        mime_type: "image/jpeg",
        bytes: written(ImageFormat::Jpeg)?,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::RecvTimeoutError;
    use std::time::Duration;

    use image::{GrayAlphaImage, Rgb, RgbImage, RgbaImage};

    use super::{
        Cursor, DECODING, DynamicImage, FilesError, ImageFormat, LumaA, PIXELS_MAX, Path, Rgba,
        WIDTH_MAX, fitted, picture,
    };

    const KINDS: [ImageFormat; 4] = [
        ImageFormat::Png,
        ImageFormat::Jpeg,
        ImageFormat::WebP,
        ImageFormat::Bmp,
    ];

    fn file(image: &DynamicImage, format: ImageFormat) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, format).expect("encoded");
        bytes.into_inner()
    }

    fn plain(width: u32, height: u32, colour: [u8; 3]) -> DynamicImage {
        RgbImage::from_pixel(width, height, Rgb(colour)).into()
    }

    fn shown(bytes: Vec<u8>) -> RgbImage {
        let shown = picture(Path::new("photo"), bytes).expect("an image");
        assert_eq!(shown.mime_type, "image/png");
        image::load_from_memory_with_format(&shown.bytes, ImageFormat::Png)
            .expect("a PNG")
            .into_rgb8()
    }

    #[test]
    fn every_kind_of_image_is_shown() {
        let white = plain(40, 20, [255; 3]);
        for format in KINDS {
            let png = shown(file(&white, format));
            assert_eq!(png.dimensions(), (40, 20), "{format:?}");
            assert_eq!(png.get_pixel(5, 5).0, [255; 3], "{format:?}");
        }
    }

    /// The history keeps what is sent: neither the pixels nor the bytes of a
    /// photo go as they are. Noise is the heaviest picture there is.
    #[test]
    fn one_image_is_decoded_at_a_time() {
        let another = DECODING.lock();
        let (done, shown) = std::sync::mpsc::channel();
        let photo = file(&plain(8, 8, [10, 20, 30]), ImageFormat::Bmp);
        let waits = std::thread::spawn(move || {
            let shown = picture(Path::new("photo.bmp"), photo).is_ok();
            done.send(shown).expect("the test listens");
        });
        let early = shown.recv_timeout(Duration::from_millis(200));
        assert_eq!(early, Err(RecvTimeoutError::Timeout));
        drop(another);
        assert_eq!(shown.recv_timeout(Duration::from_secs(10)), Ok(true));
        waits.join().expect("it ended");
    }

    #[test]
    fn a_heavy_photo_is_sent_light() {
        let mut seed = 1_u32;
        let noise = RgbImage::from_fn(1_600, 1_200, |_, _| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let [_, red, green, blue] = seed.to_le_bytes();
            Rgb([red, green, blue])
        });
        let photo = file(&noise.into(), ImageFormat::Png);
        let sent = picture(Path::new("photo"), photo.clone()).expect("an image");
        assert_eq!(sent.mime_type, "image/jpeg");
        assert!(sent.bytes.len() < photo.len() / 4, "{}", sent.bytes.len());
        let read = image::load_from_memory(&sent.bytes).expect("a JPEG");
        assert!(read.width() * read.height() <= PIXELS_MAX);
    }

    /// A file that only claims its pixels: 9,500 × 9,500 in three colours, a
    /// little past the bound, and within the library's own.
    #[test]
    fn a_small_file_that_claims_a_huge_image_is_refused() {
        let claims = |width: u32, height: u32| {
            let mut png = file(&plain(1, 1, [0; 3]), ImageFormat::Png);
            png[16..20].copy_from_slice(&width.to_be_bytes());
            png[20..24].copy_from_slice(&height.to_be_bytes());
            // The header's checksum, computed over the new size.
            let sum = crc(&png[12..29]).to_be_bytes();
            png[29..33].copy_from_slice(&sum);
            picture(Path::new("photo"), png).expect_err("refused")
        };
        for (width, height) in [(9_500, 9_500), (24_000, 24_000), (WIDTH_MAX + 1, 1)] {
            assert!(
                matches!(claims(width, height), FilesError::TooManyPixels(_)),
                "{width} x {height}"
            );
        }
        // Within the bounds, only its missing pixels are wrong.
        for (width, height) in [(9_400, 9_400), (WIDTH_MAX, 1)] {
            assert!(
                matches!(claims(width, height), FilesError::Damaged { .. }),
                "{width} x {height}"
            );
        }
    }

    /// The checksum of a PNG chunk (CRC-32, PNG specification annex D).
    fn crc(bytes: &[u8]) -> u32 {
        !bytes.iter().fold(u32::MAX, |crc, byte| {
            (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
                (crc >> 1) ^ (0xedb8_8320 * (crc & 1))
            })
        })
    }

    #[test]
    fn a_phone_s_photo_is_upright() {
        let mut jpeg = file(&plain(40, 20, [255; 3]), ImageFormat::Jpeg);
        // An Exif segment that says « turn a quarter », right after the start.
        let exif = b"\xff\xe1\0\x22Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        jpeg.splice(2..2, exif.iter().copied());
        assert_eq!(shown(jpeg).dimensions(), (20, 40));
    }

    #[test]
    fn what_is_transparent_is_white_to_its_edges() {
        for (alpha, sent) in [(255, 100), (0, 255), (128, 177)] {
            let one = RgbaImage::from_pixel(4, 4, Rgba([100, 100, 100, alpha]));
            let png = shown(file(&one.into(), ImageFormat::Png));
            assert_eq!(png.get_pixel(0, 0).0, [sent; 3], "{alpha}");
            let grey = GrayAlphaImage::from_pixel(4, 4, LumaA([100, alpha]));
            let png = shown(file(&grey.into(), ImageFormat::Png));
            assert_eq!(png.get_pixel(0, 0).0, [sent; 3], "grey, {alpha}");
        }
        // Black hidden under the transparent half, beside white: once made
        // smaller, no pixel is grey.
        let clear = RgbaImage::from_fn(1_600, 1_200, |x, _| {
            Rgba(if x < 801 { [0; 4] } else { [255; 4] })
        });
        let sent = shown(file(&clear.into(), ImageFormat::Png));
        assert!(sent.pixels().all(|pixel| pixel.0 == [255; 3]));
    }

    #[test]
    fn a_large_image_keeps_its_shape_within_the_bound() {
        for (width, height, sent) in [
            (4_000, 2_000, (1_619, 809)),
            (1_280, 1_024, (1_280, 1_024)),
            (16_000, 90, (15_264, 85)),
            (2_000_000, 1, (PIXELS_MAX, 1)),
            (1, 2_000_000, (1, PIXELS_MAX)),
        ] {
            let image = fitted(DynamicImage::new_rgb8(width, height));
            assert_eq!((image.width(), image.height()), sent);
            assert!(image.width() * image.height() <= PIXELS_MAX);
        }
    }

    #[test]
    fn what_cannot_be_shown_says_why() {
        let refused = |bytes: &[u8]| {
            picture(Path::new("photo"), bytes.to_vec())
                .expect_err("refused")
                .to_string()
        };
        let heic = refused(b"\0\0\0\x18ftypheic\0\0\0\0mif1heic\xff");
        assert!(heic.contains("image/heif"), "{heic}");
        assert!(heic.contains("PNG, JPEG, WebP and BMP"), "{heic}");
        let gif = refused(b"GIF89a\x01\0\x01\0\0\0\0;");
        assert!(gif.contains("image/gif"), "{gif}");
        let cut = refused(b"RIFF\xff\0\0\0WEBPVP8 ");
        assert!(cut.contains("damaged"), "{cut}");
        // « BMW série 3 » in Windows-1252 is a text, not a BMP.
        for text in [&b"\0\x01\xff"[..], b"BMW s\xe9rie 3"] {
            assert!(refused(text).contains("not UTF-8 text"), "{text:?}");
        }
    }
}
