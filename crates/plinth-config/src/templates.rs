//! Note templates, the same on every platform.
//!
//! The built-in ones come from the language packs. The user's own are the Markdown files in the
//! `templates` folder of the library (or `.templates`), so that syncing the library also carries
//! what was added, changed or deleted on another device.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use plinth_backend::fs;
use plinth_i18n::t;
use unicode_normalization::UnicodeNormalization;

/// Folders at the root of the library that hold the user's own templates, in this order.
pub const FOLDERS: [&str; 2] = ["templates", ".templates"];

/// How many templates are remembered as recently used.
pub const MAX_RECENT: usize = 8;

/// Where a template comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// Part of the app.
    Builtin,
    /// A file in the library.
    Library,
    /// An extension, by its id.
    Extension(String),
}

/// The start of a new note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    /// Stays the same between starts and languages; what [`remember`] keeps.
    pub id: String,
    /// Name shown to the user.
    pub name: String,
    /// Markdown as written, with `{{date}}` and `{{title}}` in it.
    pub body: String,
    /// Where it comes from.
    pub source: Source,
}

impl Template {
    /// A template of the extension `extension`.
    pub fn from_extension(extension: &str, name: &str, body: &str) -> Self {
        Self {
            id: format!("extension:{extension}/{name}"),
            name: name.to_owned(),
            body: body.to_owned(),
            source: Source::Extension(extension.to_owned()),
        }
    }

    /// Text of a note made from this template on `date` (`YYYY-MM-DD`).
    pub fn text(&self, date: &str) -> String {
        (self.body)
            .replace("{{date}}", date)
            .replace("{{title}}", &self.name)
    }
}

/// The user's own templates in the library at `root`, if there is one, and then the built-in ones.
pub fn list(root: Option<&Path>) -> Vec<Template> {
    let mut all = root.map(custom).unwrap_or_default();
    all.extend(builtin());
    all
}

/// The built-in templates in the language of the app.
pub fn builtin() -> Vec<Template> {
    [
        ("daily", t!("tpl-daily-note"), t!("tpl-daily-note-body")),
        (
            "meeting",
            t!("tpl-meeting-notes"),
            t!("tpl-meeting-notes-body"),
        ),
        ("design", t!("tpl-tech-design"), t!("tpl-tech-design-body")),
        (
            "article",
            t!("tpl-article-draft"),
            t!("tpl-article-draft-body"),
        ),
        (
            "weekly",
            t!("tpl-weekly-review"),
            t!("tpl-weekly-review-body"),
        ),
    ]
    .into_iter()
    .map(|(id, name, body)| Template {
        id: format!("builtin:{id}"),
        name: name.to_owned(),
        // The language packs drop the space at the end, without which this is no task.
        body: if body.ends_with("- [ ]") {
            format!("{body} ")
        } else {
            body.to_owned()
        },
        source: Source::Builtin,
    })
    .collect()
}

/// The user's own templates in the library at `root`, by name. Files that cannot be read are left
/// out.
pub fn custom(root: &Path) -> Vec<Template> {
    let mut all = Vec::new();
    for (folder, dir) in folders(root) {
        let mut found: Vec<Template> = entries(&dir)
            .into_iter()
            .filter(|(name, path)| {
                plinth_markdown::is_markdown(Path::new(name))
                    && !crate::sync::versions::is_copy(Path::new(name))
                    && fs::is_file(path)
            })
            .filter_map(|(file, path)| {
                let text = fs::read_to_string(&path).ok()?;
                let name = Path::new(&file).file_stem()?.to_str()?.to_owned();
                let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
                Some(Template {
                    id: format!("{folder}/{file}"),
                    name,
                    body: text.replace("\r\n", "\n"),
                    source: Source::Library,
                })
            })
            .collect();
        found.sort_by(|a, b| by_name(&a.name, &b.name).then_with(|| a.id.cmp(&b.id)));
        all.extend(found);
    }
    all
}

/// Whether the file at `rel`, a path in the library with `/`, is a template rather than a note.
pub fn is_template(rel: &str) -> bool {
    rel.split_once('/').is_some_and(|(first, rest)| {
        !rest.contains('/') && FOLDERS.iter().any(|name| first.eq_ignore_ascii_case(name))
    })
}

/// Folder of the library at `root` that the user's own templates belong in. It may not exist yet.
pub fn folder(root: &Path) -> PathBuf {
    folders(root)
        .into_iter()
        .next()
        .map_or_else(|| root.join(FOLDERS[0]), |(_, dir)| dir)
}

/// Notes that the template `id` was used, in `used`, the newest first.
pub fn remember(used: &mut Vec<String>, id: &str) {
    used.retain(|other| other != id);
    used.insert(0, id.to_owned());
    used.truncate(MAX_RECENT);
}

/// Puts the templates in `used` first, in that order. The others keep theirs.
pub fn recent_first(all: &mut [Template], used: &[String]) {
    all.sort_by_key(|template| {
        used.iter()
            .position(|id| *id == template.id)
            .unwrap_or(usize::MAX)
    });
}

/// Existing template folders with their canonical names. Letter case is ignored here because it is
/// on Windows: a folder made there must also be found on the phone.
fn folders(root: &Path) -> Vec<(&'static str, PathBuf)> {
    let entries = entries(root);
    FOLDERS
        .into_iter()
        .flat_map(|folder| {
            entries
                .iter()
                .filter(move |(name, path)| name.eq_ignore_ascii_case(folder) && fs::is_dir(path))
                .map(move |(_, path)| (folder, path.clone()))
        })
        .collect()
}

/// Names, in the form that sync uses, and paths of what is in `dir`.
fn entries(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?.nfc().collect();
            Some((name, path))
        })
        .collect()
}

fn by_name(a: &str, b: &str) -> Ordering {
    a.to_lowercase().cmp(&b.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("plinth-templates-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn write(&self, rel: &str, text: &str) {
            let path = self.0.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn ids(all: &[Template]) -> Vec<&str> {
        all.iter().map(|t| t.id.as_str()).collect()
    }

    #[test]
    fn own_templates_come_from_both_folders_and_leave_the_files_alone() {
        let dir = Folder::new("own");
        assert_eq!(folder(&dir.0), dir.0.join("templates"));
        assert!(!dir.0.join("templates").exists());
        dir.write(".templates/hidden.markdown", "h");
        assert_eq!(folder(&dir.0), dir.0.join(".templates"));
        dir.write("Templates/b.md", "\u{feff}# {{title}}\r\n{{date}}\r\n");
        dir.write("Templates/A.md", "a");
        dir.write("Templates/a.sync-conflict-1.md", "other version");
        dir.write("Templates/picture.png", "no");
        dir.write("Templates/deep/c.md", "no");
        dir.write("note.md", "no");

        let own = custom(&dir.0);
        assert_eq!(
            ids(&own),
            [
                "templates/A.md",
                "templates/b.md",
                ".templates/hidden.markdown"
            ]
        );
        assert_eq!(own[1].body, "# {{title}}\n{{date}}\n");
        assert_eq!(own[1].text("2026-12-22"), "# b\n2026-12-22\n");
        assert_eq!(own[1].source, Source::Library);
        assert_eq!(list(Some(&dir.0)).len(), 3 + builtin().len());
        assert_eq!(
            std::fs::read_to_string(dir.0.join("Templates/b.md")).unwrap(),
            "\u{feff}# {{title}}\r\n{{date}}\r\n"
        );
    }

    #[test]
    fn only_files_directly_in_a_template_folder_are_templates() {
        assert!(is_template("templates/a.md") && is_template("Templates/a.md"));
        assert!(is_template(".templates/a.md"));
        assert!(!is_template("templates/deep/a.md") && !is_template("work/templates/a.md"));
        assert!(!is_template("templates.md"));
    }

    #[test]
    fn built_in_templates_are_filled_in() {
        let all = builtin();
        assert_eq!(all.len(), 5);
        for template in all {
            let text = template.text("2026-12-22");
            assert!(!text.contains("{{") && !text.contains("tpl-"), "{text}");
            assert!(!text.ends_with("- [ ]"), "{text:?}");
        }
    }

    #[test]
    fn recently_used_templates_come_first() {
        let mut used = Vec::new();
        for id in ["builtin:weekly", "gone", "builtin:design", "builtin:weekly"] {
            remember(&mut used, id);
        }
        assert_eq!(used, ["builtin:weekly", "builtin:design", "gone"]);
        let mut all = builtin();
        recent_first(&mut all, &used);
        assert_eq!(
            ids(&all),
            [
                "builtin:weekly",
                "builtin:design",
                "builtin:daily",
                "builtin:meeting",
                "builtin:article"
            ]
        );
        for n in 0..20 {
            remember(&mut used, &n.to_string());
        }
        assert_eq!(used.len(), MAX_RECENT);
    }
}
