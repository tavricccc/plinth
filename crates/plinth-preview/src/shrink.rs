//! Compresses the pictures that are put into a library as WebP, the same way on Windows and iOS.
//!
//! The systems decode: they know the photos of phones, which way up these are and their colors.

#[cfg(windows)]
mod win;

#[cfg(windows)]
pub use win::{shrink, shrink_file, shrink_or_keep};

/// Quality without a setting, of 100.
pub const DEFAULT_QUALITY: u8 = 84;

/// As many pixels as a common photo of a phone has, 4032 x 3024. The area counts and not the longer
/// side, so that the text in a long screenshot stays readable.
pub const MAX_PIXELS: u64 = 12_200_000;

/// What the sync server takes without a storage bucket, with some room.
pub const MAX_BYTES: usize = 1_300_000;

/// The longest side that WebP allows.
const MAX_SIDE: u32 = webp_lossy::MAX_DIMENSION;

/// Encodes `rgba`, four bytes for each pixel with the alpha not multiplied, as WebP. `None` when the
/// size does not fit the pixels or is too large for WebP.
pub fn encode(width: u32, height: u32, rgba: &[u8], quality: u8) -> Option<Vec<u8>> {
    // A higher method makes photos a tenth smaller, but takes more than twice as long.
    let config = webp_lossy::Config::new(f32::from(quality.min(100))).with_method(2);
    webp_lossy::Encoder::new(config)
        .encode_rgba(width, height, rgba)
        .ok()
}

/// The size of a `width x height` picture with at most `pixels` pixels.
fn fitted(width: u32, height: u32, pixels: u64) -> (u32, u32) {
    let area = u64::from(width) * u64::from(height);
    let scale = (pixels as f64 / area.max(1) as f64)
        .sqrt()
        .min(f64::from(MAX_SIDE) / f64::from(width.max(height).max(1)))
        .min(1.0);
    let side = |side: u32| ((f64::from(side) * scale) as u32).clamp(1, MAX_SIDE);
    (side(width), side(height))
}

/// Encodes a `width x height` picture, of which `draw` gives the RGBA pixels in a certain size. It is
/// made smaller when it has too many pixels, or too many bytes at this quality.
pub fn compress(
    width: u32,
    height: u32,
    quality: u8,
    mut draw: impl FnMut(u32, u32) -> Option<Vec<u8>>,
) -> Option<Vec<u8>> {
    let mut size = fitted(width, height, MAX_PIXELS);
    for _ in 0..3 {
        let bytes = encode(size.0, size.1, &draw(size.0, size.1)?, quality)?;
        if bytes.len() <= MAX_BYTES {
            return Some(bytes);
        }
        let area = f64::from(size.0) * f64::from(size.1);
        // Fewer pixels hold more detail each, so the bytes shrink a little less than the area.
        let pixels = area * 0.85 * MAX_BYTES as f64 / bytes.len() as f64;
        size = fitted(size.0, size.1, pixels as u64);
    }
    encode(size.0, size.1, &draw(size.0, size.1)?, quality)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_made_to_fit_and_keep_their_transparency() {
        assert_eq!(fitted(4032, 3024, MAX_PIXELS), (4032, 3024));
        assert_eq!(fitted(1200, 9000, MAX_PIXELS), (1200, 9000));
        assert_eq!(fitted(8064, 6048, MAX_PIXELS), (4033, 3024));
        assert_eq!(fitted(100, 40_000, MAX_PIXELS).1, MAX_SIDE);

        // Noise does not compress: this only fits when it gets smaller.
        let mut seed = 1u32;
        let mut noise = |n: usize| -> Vec<u8> {
            (0..n)
                .map(|at| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    if at % 4 == 3 { 128 } else { (seed >> 24) as u8 }
                })
                .collect()
        };
        let mut sizes = Vec::new();
        let bytes = compress(2000, 1500, 84, |w, h| {
            sizes.push((w, h));
            Some(noise((w * h * 4) as usize))
        })
        .unwrap();
        assert!(sizes.len() > 1 && bytes.len() <= MAX_BYTES, "{sizes:?}");
        let mut decoder =
            image_webp::WebPDecoder::new(std::io::Cursor::new(bytes.as_slice())).unwrap();
        assert_eq!(Some(&decoder.dimensions()), sizes.last());
        let mut pixels = vec![0; decoder.output_buffer_size().unwrap()];
        decoder.read_image(&mut pixels).unwrap();
        assert!(decoder.has_alpha() && pixels.iter().skip(3).step_by(4).all(|&a| a == 128));
    }
}
