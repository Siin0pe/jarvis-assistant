//! An image file, as the model server can read it.
//!
//! llama-server reads PNG and JPEG with every build; a WebP only with a build
//! that has a video decoder (`tools/mtmd/mtmd-helper.cpp`, b13098). The other
//! kinds shown here are turned into a PNG first.

use std::io::Cursor;
use std::path::Path;

use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, ImageReader, Rgba, RgbaImage};

use crate::error::FilesError;

/// The most pixels an image turned into a PNG keeps: 1,280 visual tokens of
/// 32x32 pixels, the most the vision projector reads (`--image-max-tokens`,
/// `docs/rules/numbers.md`). More would only make the PNG heavier.
const PIXELS_MAX: u32 = 1_280 * 32 * 32;

/// An image for the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Its kind, `image/png` or `image/jpeg`.
    pub mime_type: &'static str,
    /// The file it is.
    pub bytes: Vec<u8>,
}

/// The image in `bytes`, read at `path`: a PNG or a JPEG as it is, a WebP, a
/// GIF (its first frame) or a BMP as a PNG. The bytes say which it is, never
/// the name.
///
/// # Errors
///
/// [`FilesError::NotShown`] for another kind of image,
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
        "image/png" | "image/jpeg" => {
            return Ok(Picture {
                mime_type: kind,
                bytes,
            });
        }
        "image/webp" => ImageFormat::WebP,
        "image/gif" => ImageFormat::Gif,
        "image/bmp" => ImageFormat::Bmp,
        _ => {
            return Err(FilesError::NotShown {
                path: path.to_owned(),
                kind,
            });
        }
    };
    let damaged = |source| FilesError::Damaged {
        path: path.to_owned(),
        source,
    };
    // The reader's default limits hold the memory of a small file that
    // claims a huge picture (512 MiB, `image::Limits`).
    let decoded = ImageReader::with_format(Cursor::new(bytes), format)
        .decode()
        .map_err(damaged)?;
    let mut png = Cursor::new(Vec::new());
    on_white(&fitted(decoded))
        .write_to(&mut png, ImageFormat::Png)
        .map_err(damaged)?;
    Ok(Picture {
        mime_type: "image/png",
        bytes: png.into_inner(),
    })
}

/// `image` brought within [`PIXELS_MAX`], its shape kept.
fn fitted(image: DynamicImage) -> DynamicImage {
    let (width, height) = (u64::from(image.width()), u64::from(image.height()));
    let most = u64::from(PIXELS_MAX);
    if width * height <= most {
        return image;
    }
    // The widest that fits: width² × height / width within the bound.
    let wide = (most * width / height).isqrt().clamp(1, width);
    let high = (wide * height / width).clamp(1, most / wide);
    let side = |pixels: u64| u32::try_from(pixels).unwrap_or(u32::MAX);
    image.resize_exact(side(wide), side(high), FilterType::Triangle)
}

/// `image` on a white page: the server drops transparency, which would leave
/// a drawing on whatever colour its transparent pixels hold, often black.
fn on_white(image: &DynamicImage) -> DynamicImage {
    if !image.color().has_alpha() {
        return image.clone();
    }
    let white = Rgba([u8::MAX; 4]);
    let mut page = RgbaImage::from_pixel(image.width(), image.height(), white);
    image::imageops::overlay(&mut page, &image.to_rgba8(), 0, 0);
    DynamicImage::ImageRgba8(page).to_rgb8().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encoded(image: &DynamicImage, format: ImageFormat) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, format).expect("encoded");
        bytes.into_inner()
    }

    fn plain(width: u32, height: u32, colour: [u8; 4]) -> DynamicImage {
        RgbaImage::from_pixel(width, height, Rgba(colour)).into()
    }

    fn shown(bytes: Vec<u8>) -> DynamicImage {
        let shown = picture(Path::new("photo"), bytes).expect("an image");
        assert_eq!(shown.mime_type, "image/png");
        image::load_from_memory_with_format(&shown.bytes, ImageFormat::Png).expect("a PNG")
    }

    #[test]
    fn a_webp_a_gif_and_a_bmp_become_a_png() {
        let red = plain(40, 20, [255, 0, 0, 255]);
        for format in [ImageFormat::WebP, ImageFormat::Gif, ImageFormat::Bmp] {
            let png = shown(encoded(&red, format));
            assert_eq!((png.width(), png.height()), (40, 20), "{format:?}");
            assert_eq!(png.to_rgb8().get_pixel(5, 5).0, [255, 0, 0], "{format:?}");
        }
    }

    #[test]
    fn a_png_and_a_jpeg_are_sent_as_they_are() {
        let image = DynamicImage::from(plain(8, 8, [1, 2, 3, 255]).to_rgb8());
        let png = encoded(&image, ImageFormat::Png);
        let jpeg = vec![0xff, 0xd8, 0xff, 0xe0, 0, 16];
        for (mime_type, bytes) in [("image/png", png), ("image/jpeg", jpeg)] {
            assert_eq!(
                picture(Path::new("x"), bytes.clone()).expect("an image"),
                Picture { mime_type, bytes }
            );
        }
    }

    #[test]
    fn what_is_transparent_is_white() {
        let clear = encoded(&plain(4, 4, [0, 0, 0, 0]), ImageFormat::WebP);
        assert_eq!(shown(clear).to_rgb8().get_pixel(1, 1).0, [255; 3]);
    }

    #[test]
    fn a_large_image_keeps_its_shape_within_the_bound() {
        for (width, height, sent) in [
            (4_000, 2_000, (1_619, 809)),
            (1_280, 1_024, (1_280, 1_024)),
            (16_000, 90, (15_264, 85)),
        ] {
            let image = fitted(plain(width, height, [9, 9, 9, 255]));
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
        assert!(heic.contains("PNG, JPEG, WebP, GIF and BMP"), "{heic}");
        let cut = refused(b"RIFF\xff\0\0\0WEBPVP8 ");
        assert!(cut.contains("damaged"), "{cut}");
        assert!(refused(b"\0\x01\xff").contains("not UTF-8 text"));
    }
}
