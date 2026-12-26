//! Reads pictures with the Windows Imaging Component, which can open HEIC as well if the codec from
//! the store is there.

use std::path::Path;

use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform,
    ColorManagementMode, ExifOrientationMode,
};
use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};

use super::compress;
use crate::image::density;

/// Formats that all apps show, so that the original can stay when it is the smaller one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Common,
    Rare,
}

/// The kind of picture in `bytes`. `None` for what is left alone: animations, drawings, icons and
/// what is WebP already.
fn kind(bytes: &[u8]) -> Option<Kind> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        // An animation says so before its pixels.
        let head = bytes.windows(4).position(|name| name == b"IDAT")?;
        let animated = bytes[..head].windows(4).any(|name| name == b"acTL");
        return (!animated).then_some(Kind::Common);
    }
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        return Some(Kind::Common);
    }
    let rare = bytes.starts_with(b"BM")
        || bytes.starts_with(b"II*\0")
        || bytes.starts_with(b"MM\0*")
        || (bytes.get(4..8) == Some(b"ftyp")
            && bytes.get(8..12).is_some_and(|brand| {
                [b"heic", b"heix", b"mif1", b"avif"].contains(&brand.try_into().unwrap_or(b"    "))
            }));
    rare.then_some(Kind::Rare)
}

/// Decodes `bytes` and encodes them as WebP. Waits for the system, so not on a thread with a window.
fn webp(bytes: &[u8], quality: u8) -> windows::core::Result<Option<Vec<u8>>> {
    let stream = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&stream)?;
    writer.WriteBytes(bytes)?;
    writer.StoreAsync()?.join()?;
    writer.DetachStream()?;
    stream.Seek(0)?;
    let decoder = BitmapDecoder::CreateAsync(&stream)?.join()?;
    if decoder.FrameCount()? != 1 {
        return Ok(None);
    }
    let (width, height) = (
        decoder.OrientedPixelWidth()?,
        decoder.OrientedPixelHeight()?,
    );
    // The size to scale to is that of the picture before it is turned the right way up.
    let turned = decoder.PixelWidth()? != width;
    let draw = |width: u32, height: u32| -> windows::core::Result<Vec<u8>> {
        let transform = BitmapTransform::new()?;
        let (across, down) = if turned {
            (height, width)
        } else {
            (width, height)
        };
        transform.SetScaledWidth(across)?;
        transform.SetScaledHeight(down)?;
        transform.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
        let pixels = decoder
            .GetPixelDataTransformedAsync(
                BitmapPixelFormat::Rgba8,
                BitmapAlphaMode::Straight,
                &transform,
                ExifOrientationMode::RespectExifOrientation,
                ColorManagementMode::ColorManageToSRgb,
            )?
            .join()?;
        Ok(pixels.DetachPixelData()?.to_vec())
    };
    Ok(compress(width, height, quality, |w, h| draw(w, h).ok()))
}

/// Compresses the picture `bytes`, which is called `name`, and returns its new name and bytes. `None`
/// when it should stay as it is.
pub fn shrink(name: &str, bytes: &[u8], quality: u8) -> Option<(String, Vec<u8>)> {
    let kind = kind(bytes)?;
    // The thread of the caller may be the one of the window.
    let small = std::thread::scope(|scope| scope.spawn(|| webp(bytes, quality)).join())
        .ok()?
        .ok()??;
    if kind == Kind::Common && small.len() >= bytes.len() {
        return None;
    }
    let path = Path::new(name);
    let mut name = path.file_stem()?.to_string_lossy().into_owned();
    let density = density(Some(path), bytes);
    if density > 1 && !name.ends_with(&format!("@{density}x")) {
        name.push_str(&format!("@{density}x"));
    }
    Some((name + ".webp", small))
}

/// As [`shrink`], for the file at `path`.
pub fn shrink_file(path: &Path, quality: u8) -> Option<(String, Vec<u8>)> {
    let name = path.file_name()?.to_string_lossy();
    shrink(&name, &dayleaf_backend::fs::read(path).ok()?, quality)
}

/// Name and bytes to save a picture with: compressed if there is a `quality`, and else as it is.
pub fn shrink_or_keep(name: String, bytes: Vec<u8>, quality: Option<u8>) -> (String, Vec<u8>) {
    quality
        .and_then(|quality| shrink(&name, &bytes, quality))
        .unwrap_or((name, bytes))
}
