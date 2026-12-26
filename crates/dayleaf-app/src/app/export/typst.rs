//! Typst documents as PDF, PNG or SVG, typeset anew from the text on screen.

use std::path::{Path, PathBuf};

use dayleaf_typst::{Engine, Place};

use super::{ExportFormat, ExportSnapshot};
use crate::app::preview::pdf::typst::{fonts, said};

/// Formats a Typst document can become.
pub(crate) const FORMATS: [ExportFormat; 3] =
    [ExportFormat::Pdf, ExportFormat::Png, ExportFormat::Svg];

/// Writes the document and returns the file to show: the first one if each page has its own.
pub(super) fn export(snapshot: &ExportSnapshot, place: &Place) -> Result<PathBuf, String> {
    let mut engine = Engine::new(fonts(), place);
    engine.set_utc_offset(crate::system::utc_offset_minutes());
    let outcome = engine.typeset(&snapshot.source);
    if !outcome.typeset {
        let error = outcome.messages.into_iter().find(|message| message.error);
        return Err(error.map(|error| said(&error)).unwrap_or_default());
    }
    let target = &snapshot.target;
    let pages: Vec<Vec<u8>> = match snapshot.format {
        ExportFormat::Pdf => vec![engine.pdf()?],
        ExportFormat::Png => {
            let scale = f64::from(snapshot.options.image_scale);
            let png = |page| engine.png(page, scale);
            (0..engine.pages().len()).filter_map(png).collect()
        }
        ExportFormat::Svg => (0..engine.pages().len())
            .filter_map(|page| engine.svg(page).map(String::into_bytes))
            .collect(),
        _ => return Err(dayleaf_i18n::t!("preview-mode-unsupported").to_owned()),
    };
    let files = page_files(target, pages.len(), |path| {
        dayleaf_backend::fs::symlink_metadata(path).is_ok()
    });
    for (file, bytes) in files.iter().zip(pages) {
        dayleaf_backend::fs::write(file, &bytes).map_err(|error| error.to_string())?;
    }
    Ok(files.into_iter().next().unwrap_or_else(|| target.clone()))
}

/// The files for `count` pages. One page goes to `target`, which the user has chosen and allowed to be
/// replaced. Several are numbered beside it, under a name that replaces no other file.
fn page_files(target: &Path, count: usize, taken: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    if count <= 1 {
        return vec![target.to_path_buf()];
    }
    let stem = target.file_stem().unwrap_or_default().to_string_lossy();
    let extension = target.extension().unwrap_or_default().to_string_lossy();
    let digits = count.to_string().len();
    let named = |stem: &str| -> Vec<_> {
        (1..=count)
            .map(|page| target.with_file_name(format!("{stem}-{page:0digits$}.{extension}")))
            .collect()
    };
    let mut files = named(&stem);
    let mut n = 2;
    while files.iter().any(|file| taken(file)) {
        files = named(&format!("{stem} {n}"));
        n += 1;
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_pages_replace_no_other_file() {
        let target = Path::new("/a/trip.png");
        assert_eq!(page_files(target, 1, |_| true), [target]);
        let names = |taken: &str| -> Vec<_> {
            page_files(target, 10, |path| path == Path::new(taken))
                .iter()
                .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
                .collect()
        };
        assert_eq!(names("")[0], "trip-01.png");
        assert_eq!(names("")[9], "trip-10.png");
        assert_eq!(names("/a/trip-03.png")[0], "trip 2-01.png");
    }
}
