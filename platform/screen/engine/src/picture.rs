//! The picture an answer carries (ADR 0155, decision 3): the screen as it
//! was taken, a PNG, held within [`SIDE`] pixels a side and [`BYTES`]. One
//! that fits goes as it is. A larger one is scaled down, and one still too
//! heavy as a PNG, as a wallpaper under the windows makes it, goes as a
//! JPEG.

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat};
use std::io::Cursor;

/// The longest side of the picture an answer carries, in pixels.
pub const SIDE: u32 = 1920;

/// The most bytes of the picture an answer carries: 2 MiB.
pub const BYTES: usize = 2 * 1024 * 1024;

/// The JPEG qualities tried in turn, before the picture is made smaller.
const QUALITIES: [u8; 3] = [85, 70, 55];

/// A picture within the bounds, and the size of the screen it is of.
pub struct Bounded {
    /// Its kind: `image/png`, or `image/jpeg`.
    pub mime: &'static str,
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// The size it was taken at, the screen's own pixels.
    pub taken: (u32, u32),
}

/// `png`, the screen as taken, within the bounds; or why it does not read
/// as a picture.
pub fn bound(png: &[u8]) -> Result<Bounded, String> {
    let read = image::load_from_memory_with_format(png, ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    let taken = (read.width(), read.height());
    if taken.0.max(taken.1) <= SIDE && png.len() <= BYTES {
        return Ok(Bounded {
            mime: "image/png",
            bytes: png.to_vec(),
            width: taken.0,
            height: taken.1,
            taken,
        });
    }
    let mut side = SIDE;
    let mut scaled = within(&read, side);
    if let Some(bytes) = encoded(&scaled, None).filter(|bytes| bytes.len() <= BYTES) {
        return Ok(bounded("image/png", bytes, &scaled, taken));
    }
    loop {
        for quality in QUALITIES {
            if let Some(bytes) =
                encoded(&scaled, Some(quality)).filter(|bytes| bytes.len() <= BYTES)
            {
                return Ok(bounded("image/jpeg", bytes, &scaled, taken));
            }
        }
        // No screen comes here: a picture of noise alone does.
        side /= 2;
        if side == 0 {
            return Err("it does not fit in 2 MiB at any size".to_owned());
        }
        scaled = within(&read, side);
    }
}

fn bounded(mime: &'static str, bytes: Vec<u8>, of: &DynamicImage, taken: (u32, u32)) -> Bounded {
    Bounded {
        mime,
        bytes,
        width: of.width(),
        height: of.height(),
        taken,
    }
}

/// `picture`, no side longer than `side`, its shape kept.
fn within(picture: &DynamicImage, side: u32) -> DynamicImage {
    if picture.width().max(picture.height()) <= side {
        return picture.clone();
    }
    picture.resize(side, side, FilterType::Triangle)
}

/// `picture` as a JPEG of `quality`, or with none as a PNG.
fn encoded(picture: &DynamicImage, quality: Option<u8>) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    match quality {
        Some(quality) => picture
            .to_rgb8()
            .write_with_encoder(JpegEncoder::new_with_quality(&mut bytes, quality))
            .ok()?,
        None => picture
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .ok()?,
    }
    Some(bytes)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    /// A PNG of `width` by `height`: plain, or of noise, which no codec
    /// makes small.
    pub(crate) fn png(width: u32, height: u32, noise: bool) -> Vec<u8> {
        let mut seed = 0x2545_f491_u32;
        let picture = RgbImage::from_fn(width, height, |x, _| {
            if !noise {
                return Rgb([(x % 256) as u8, 40, 90]);
            }
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let [r, g, b, _] = seed.to_le_bytes();
            Rgb([r, g, b])
        });
        let mut bytes = Vec::new();
        DynamicImage::ImageRgb8(picture)
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .unwrap();
        bytes
    }

    #[test]
    fn a_picture_that_fits_goes_as_it_was_taken() {
        let taken = png(1280, 800, false);
        let bounded = bound(&taken).unwrap();
        assert_eq!(bounded.mime, "image/png");
        assert_eq!(bounded.bytes, taken);
        assert_eq!((bounded.width, bounded.height), (1280, 800));
        assert_eq!(bounded.taken, (1280, 800));
    }

    #[test]
    fn a_larger_screen_is_scaled_to_the_longest_side_and_says_its_own_size() {
        let bounded = bound(&png(3840, 2160, false)).unwrap();
        assert_eq!((bounded.width, bounded.height), (1920, 1080));
        assert_eq!(bounded.taken, (3840, 2160));
        assert!(bounded.bytes.len() <= BYTES);
        // Two outputs side by side, tall ones too.
        let tall = bound(&png(1080, 3840, false)).unwrap();
        assert_eq!((tall.width, tall.height), (540, 1920));
    }

    #[test]
    fn a_picture_too_heavy_as_a_png_goes_as_a_jpeg_within_the_bytes() {
        let bounded = bound(&png(1920, 1200, true)).unwrap();
        assert_eq!(bounded.mime, "image/jpeg");
        assert!(bounded.bytes.len() <= BYTES);
        assert_eq!(bounded.taken, (1920, 1200));
        let read = image::load_from_memory(&bounded.bytes).unwrap();
        assert_eq!(
            (read.width(), read.height()),
            (bounded.width, bounded.height)
        );
    }

    #[test]
    fn what_is_no_picture_says_so() {
        assert!(bound(b"not a png").is_err());
    }
}
