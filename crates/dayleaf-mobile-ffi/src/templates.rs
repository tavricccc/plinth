//! Templates for the "+" panel of the phone, from the same source as on the desktop.

use std::path::Path;

use dayleaf_config::templates;
use dayleaf_i18n::Locale;
use serde::Serialize;

/// One template, ready to be written into a new note.
#[derive(Debug, Serialize)]
pub struct MobileTemplate {
    /// What the app remembers when it is used.
    pub id: String,
    /// Name shown to the user.
    pub name: String,
    /// Text of the note.
    pub text: String,
}

/// The user's own templates in the library at `root` and the built-in ones, filled in for `date`.
/// Those in `used`, the ids of what was used last, come first.
pub fn templates(root: &Path, used: &[String], date: &str) -> Vec<MobileTemplate> {
    // The only language of the app.
    dayleaf_i18n::set_locale(Locale::ZhTw);
    let mut all = templates::list(Some(root));
    templates::recent_first(&mut all, used);
    all.into_iter()
        .map(|template| MobileTemplate {
            text: template.text(date),
            id: template.id,
            name: template.name,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_are_in_the_language_of_the_app() {
        let used = ["gone".to_owned(), "builtin:meeting".to_owned()];
        let all = templates(Path::new("/nowhere"), &used, "2026-12-22");
        assert_eq!((all.len(), all[0].name.as_str()), (5, "會議記錄"));
        assert!(all[0].text.starts_with("# 會議記錄 · 2026-12-22\n"));
    }
}
