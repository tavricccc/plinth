//! 扫描并清理工作区或当前笔记目录下未被任何 Markdown 文档引用的本地图片。

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

use plinth_editor::display_name;
use plinth_i18n::t;
use plinth_preview::note_links::extract_raw_targets;

use super::*;

const IGNORED_DIRS: &[&str] = &["node_modules", "target"];
const MARKDOWN_EXTS: &[&str] = &["md", "markdown", "mdown", "mkd", "mkdn"];
const MAX_PREVIEW_LIST: usize = 10;

fn is_markdown_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| MARKDOWN_EXTS.iter().any(|m| ext.eq_ignore_ascii_case(m)))
}

fn canonical_or_lexical(path: &Path) -> PathBuf {
    plinth_config::files::canonicalize(path).unwrap_or_else(|_| normalize_lexical(path))
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if !matches!(
                    out.components().next_back(),
                    None | Some(Component::ParentDir | Component::RootDir | Component::Prefix(_))
                ) {
                    out.pop();
                } else if !out.has_root() {
                    out.push(comp);
                }
            }
            _ => out.push(comp),
        }
    }
    out
}

fn collect_dir(
    root: &Path,
    collect_markdown: bool,
    visited_dirs: &mut HashSet<PathBuf>,
    md_files: &mut Vec<PathBuf>,
    images: &mut Vec<PathBuf>,
) {
    let Ok(rd) = plinth_backend::fs::read_dir(root) else {
        return;
    };
    let mut entries = Vec::new();
    for entry in rd.flatten() {
        entries.push(entry.path());
    }
    entries.sort();
    for path in entries {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with('.') || IGNORED_DIRS.contains(&name) {
            continue;
        }
        if plinth_backend::fs::is_symlink(&path) {
            continue;
        }
        if plinth_backend::fs::is_dir(&path) {
            let key = canonical_or_lexical(&path);
            if visited_dirs.insert(key) {
                collect_dir(&path, collect_markdown, visited_dirs, md_files, images);
            }
        } else if plinth_backend::fs::is_file(&path) {
            if collect_markdown && is_markdown_file(&path) {
                md_files.push(path);
            } else if plinth_editor::paste::is_markdown_image(&path) {
                images.push(path);
            }
        }
    }
}

fn is_external_url(raw: &str) -> bool {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.starts_with('#') || lower.is_empty() {
        return true;
    }
    if let Some((scheme, _)) = lower.split_once(':')
        && !scheme.contains(['/', '\\', ' '])
        && scheme.len() > 1
    {
        return !scheme.eq_ignore_ascii_case("file");
    }
    false
}

fn clean_link_target(raw: &str) -> Option<String> {
    let mut t = raw.trim();
    if t.starts_with('<') && t.ends_with('>') && t.len() >= 2 {
        t = &t[1..t.len() - 1];
    }
    let t = t.trim();
    if t.is_empty() || is_external_url(t) {
        return None;
    }
    let t = t
        .strip_prefix("file://")
        .or_else(|| t.strip_prefix("FILE://"))
        .unwrap_or(t);
    let no_frag = t.split(['#', '?']).next().unwrap_or("").trim();
    if no_frag.is_empty() {
        return None;
    }
    Some(plinth_core::percent::decode(no_frag).into_owned())
}

fn extract_wiki_embeds(text: &str, targets: &mut Vec<String>) {
    let mut in_fence = false;
    let mut fence_char = '`';
    for line in text.lines() {
        let trimmed = line.trim_start();
        let fence = trimmed.chars().next().filter(|&c| {
            (c == '`' || c == '~') && trimmed.chars().take_while(|&x| x == c).count() >= 3
        });
        if let Some(fc) = fence {
            if !in_fence {
                in_fence = true;
                fence_char = fc;
            } else if fc == fence_char {
                in_fence = false;
            }
            continue;
        }
        if in_fence {
            continue;
        }
        let mut rest = line;
        while let Some(pos) = rest.find("![[") {
            let after = &rest[pos + 3..];
            let Some(end) = after.find("]]") else {
                break;
            };
            let inner = after[..end].split('|').next().unwrap_or("").trim();
            if !inner.is_empty() {
                targets.push(inner.to_owned());
            }
            rest = &after[end + 2..];
        }
    }
}

fn extract_doc_image_targets(text: &str) -> Vec<String> {
    let mut targets = extract_raw_targets(text);
    extract_wiki_embeds(text, &mut targets);
    targets
}

fn mark_referenced(
    raw_target: &str,
    md_dir: &Path,
    scope_root: &Path,
    image_by_name: &HashMap<String, Vec<PathBuf>>,
    referenced: &mut HashSet<PathBuf>,
) {
    let Some(decoded) = clean_link_target(raw_target) else {
        return;
    };
    let rel = PathBuf::from(&decoded);
    let candidate = if rel.is_absolute() {
        rel
    } else {
        md_dir.join(&rel)
    };
    referenced.insert(canonical_or_lexical(&candidate));
    if !decoded.starts_with("./")
        && !decoded.starts_with("../")
        && !Path::new(&decoded).is_absolute()
    {
        let root_candidate = scope_root.join(&decoded);
        referenced.insert(canonical_or_lexical(&root_candidate));
        if !decoded.contains(['/', '\\'])
            && let Some(matches) = image_by_name.get(&decoded.to_ascii_lowercase())
        {
            for m in matches {
                referenced.insert(m.clone());
            }
        }
    }
}

/// 扫描 `scope_root` 内未被任何 Markdown 文档引用的本地图片，
/// 优先使用 `open_docs` 中的内存最新内容（含未保存草稿），避免误删尚未保存的新增引用。
///
/// 安全保证：
/// - 仅扫描位于 `scope_root` 目录内的图片，跳过扫描目录以外的附件目录，避免影响其他工作区。
/// - 若存在无法完整读取的 Markdown 笔记，立即中止并返回该路径，避免漏检引用而误删图片。
pub(crate) fn scan_unused_images_checked(
    scope_root: &Path,
    open_docs: &[(Option<PathBuf>, String)],
    extra_image_dirs: &[PathBuf],
) -> Result<Vec<PathBuf>, PathBuf> {
    let mut visited_dirs = HashSet::new();
    let scope_canon = canonical_or_lexical(scope_root);
    visited_dirs.insert(scope_canon.clone());

    let mut md_files = Vec::new();
    let mut images = Vec::new();
    collect_dir(
        scope_root,
        true,
        &mut visited_dirs,
        &mut md_files,
        &mut images,
    );
    for dir in extra_image_dirs {
        let dir_canon = canonical_or_lexical(dir);
        // 仅允许扫描位于 scope_root 内部的附加目录，跳过外部目录以保护其他工作区图片。
        if dir_canon.starts_with(&scope_canon)
            && visited_dirs.insert(dir_canon)
            && plinth_backend::fs::is_dir(dir)
        {
            collect_dir(dir, false, &mut visited_dirs, &mut md_files, &mut images);
        }
    }

    let mut open_map: HashMap<PathBuf, &str> = HashMap::new();
    let mut unsaved_docs: Vec<&str> = Vec::new();
    let mut seen_md = HashSet::new();
    for path in &md_files {
        seen_md.insert(canonical_or_lexical(path));
    }
    for (maybe_path, text) in open_docs {
        if let Some(path) = maybe_path {
            let key = canonical_or_lexical(path);
            open_map.insert(key.clone(), text.as_str());
            if is_markdown_file(path) && seen_md.insert(key) {
                md_files.push(path.clone());
            }
        } else {
            unsaved_docs.push(text.as_str());
        }
    }

    let mut unique_images = Vec::new();
    let mut seen_imgs = HashSet::new();
    let mut image_by_name: HashMap<String, Vec<PathBuf>> = HashMap::new();
    for img in images {
        let canon = canonical_or_lexical(&img);
        if !canon.starts_with(&scope_canon) || !seen_imgs.insert(canon.clone()) {
            continue;
        }
        if let Some(name) = img.file_name().and_then(|n| n.to_str()) {
            image_by_name
                .entry(name.to_ascii_lowercase())
                .or_default()
                .push(canon.clone());
        }
        unique_images.push((canon, img));
    }

    let mut referenced = HashSet::new();
    for md in md_files {
        let canon = canonical_or_lexical(&md);
        let owned;
        let text = if let Some(buf) = open_map.get(&canon) {
            *buf
        } else {
            let Ok(disk) = plinth_backend::fs::read_to_string(&md) else {
                return Err(md);
            };
            owned = disk;
            &owned
        };
        let md_dir = md.parent().unwrap_or(scope_root);
        for target in extract_doc_image_targets(text) {
            mark_referenced(
                &target,
                md_dir,
                &scope_canon,
                &image_by_name,
                &mut referenced,
            );
        }
    }
    for text in unsaved_docs {
        for target in extract_doc_image_targets(text) {
            mark_referenced(
                &target,
                scope_root,
                &scope_canon,
                &image_by_name,
                &mut referenced,
            );
        }
    }

    let mut unused: Vec<PathBuf> = unique_images
        .into_iter()
        .filter(|(canon, _)| !referenced.contains(canon))
        .map(|(_, path)| path)
        .collect();
    unused.sort();
    Ok(unused)
}

/// 兼容旧调用的未使用图片扫描入口（读取失败时返回空列表）。
#[allow(dead_code)]
pub(crate) fn scan_unused_images(
    scope_root: &Path,
    open_docs: &[(PathBuf, String)],
    extra_image_dirs: &[PathBuf],
) -> Vec<PathBuf> {
    let wrapped: Vec<(Option<PathBuf>, String)> = open_docs
        .iter()
        .map(|(p, t)| (Some(p.clone()), t.clone()))
        .collect();
    scan_unused_images_checked(scope_root, &wrapped, extra_image_dirs).unwrap_or_default()
}

fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

impl App {
    /// 扫描工作区（或当前保存笔记所在目录）内未被任何 Markdown 文档引用的本地图片（遇到不可读笔记时返回 `Err`）。
    pub(crate) fn find_unused_images_checked(
        &self,
    ) -> Option<Result<(PathBuf, Vec<PathBuf>), PathBuf>> {
        let scope_root = self.editor.root().map(Path::to_path_buf).or_else(|| {
            self.editor
                .active()
                .and_then(|d| d.path.as_deref())
                .and_then(Path::parent)
                .map(Path::to_path_buf)
        })?;
        let open_docs: Vec<(Option<PathBuf>, String)> = self
            .editor
            .documents
            .iter()
            .filter_map(|doc| {
                let text = doc.text().rope()?.to_string();
                Some((doc.path.clone(), text))
            })
            .collect();
        let mut extra = Vec::new();
        if let Some(folder) = self.markdown_image_folder() {
            extra.push(folder);
        }
        Some(
            scan_unused_images_checked(&scope_root, &open_docs, &extra)
                .map(|unused| (scope_root, unused)),
        )
    }

    /// 扫描工作区（或当前保存笔记所在目录）内未被任何 Markdown 文档引用的本地图片。
    #[cfg(test)]
    pub(crate) fn find_unused_images(&self) -> Option<(PathBuf, Vec<PathBuf>)> {
        self.find_unused_images_checked()?.ok()
    }

    /// 扫描并预览未被引用的本地图片，确认后安全移入系统回收站/废纸篓。
    pub(in crate::app) fn clean_unused_images(&mut self) {
        let Some(scan_result) = self.find_unused_images_checked() else {
            self.notify(NoticeKind::Warning, t!("workspace-unused-images-no-scope"));
            return;
        };
        let (scope_root, unused) = match scan_result {
            Ok(pair) => pair,
            Err(unreadable) => {
                let name = display_name(&unreadable);
                self.notify(
                    NoticeKind::Warning,
                    format!("Cannot clean unused images: failed to read {name}"),
                );
                return;
            }
        };
        if unused.is_empty() {
            self.flash_done(t!("workspace-unused-images-none"));
            return;
        }
        if self.window.handle.is_none() {
            self.delete_entries(&unused, false);
            return;
        }
        let total_bytes: u64 = unused
            .iter()
            .filter_map(|p| plinth_backend::fs::metadata(p).ok().map(|m| m.len))
            .sum();
        let mut lines = Vec::new();
        for path in unused.iter().take(MAX_PREVIEW_LIST) {
            let rel = path.strip_prefix(&scope_root).unwrap_or(path);
            lines.push(format!("• {}", rel.display()));
        }
        if unused.len() > MAX_PREVIEW_LIST {
            lines.push(format!(
                "• … ({})",
                t!(
                    "workspace-unused-images-more",
                    count = unused.len() - MAX_PREVIEW_LIST
                )
            ));
        }
        let title = t!("workspace-unused-images-confirm", count = unused.len());
        let detail = t!(
            "workspace-unused-images-detail",
            size = format_bytes(total_bytes),
            list = lines.join("\n")
        );
        let button = t!("common-trash-move");
        let _ = display_name(&scope_root);
        self.show_confirm(&title, &detail, button, move |ok| {
            ok.then(|| UserEvent::Delete(unused.clone(), false))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "plinth-unused-images-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn skips_attachments_outside_scope_and_protects_unsaved_note_refs() {
        let root = temp_dir("scope");
        let scope = root.join("ws-a");
        let outside = root.join("ws-b");
        std::fs::create_dir_all(&scope).unwrap();
        std::fs::create_dir_all(&outside).unwrap();

        let used_in_unsaved = scope.join("draft-pic.png");
        let unused_in_scope = scope.join("orphan.png");
        let outside_img = outside.join("other-ws.png");
        std::fs::write(&used_in_unsaved, b"png").unwrap();
        std::fs::write(&unused_in_scope, b"png").unwrap();
        std::fs::write(&outside_img, b"png").unwrap();

        let open_docs = vec![(
            None,
            "See ![](draft-pic.png) in my unsaved draft".to_owned(),
        )];
        let found =
            scan_unused_images_checked(&scope, &open_docs, std::slice::from_ref(&outside)).unwrap();

        assert_eq!(found, vec![unused_in_scope]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
