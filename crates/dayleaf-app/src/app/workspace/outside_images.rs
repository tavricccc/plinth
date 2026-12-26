//! 把笔记中位于库外的本机图片复制进库，并把链接改为库内的副本；库外原图不动。
//!
//! 先扫描并列出受影响的笔记和图片，用户确认之后才复制。只处理确认过的图片，其间新出现的不管。

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use dayleaf_editor::{display_name, paste};
use dayleaf_i18n::t;
use dayleaf_markdown::resize::readdress_images;
use dayleaf_preview::shrink::shrink_or_keep;

use super::link_rewrite::LinkRewriteFile;
use super::unused_images::{canonical_or_lexical, collect_dir};
use super::*;
use crate::app::editor::paste::image_link;
use crate::app::preview::markdown::local_target;

/// 确认框中最多列出的笔记数。
const MAX_LISTED_NOTES: usize = 8;

/// 用到库外图片的一篇笔记。
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct NoteWithOutsideImages {
    pub(crate) note: PathBuf,
    /// 其中的库外图片（规范路径），不重复。
    pub(crate) images: BTreeSet<PathBuf>,
}

/// 扫描结果。
#[derive(Debug, Default)]
pub(crate) struct OutsideImages {
    pub(crate) notes: Vec<NoteWithOutsideImages>,
    /// 读不出内容、因此没有检查的笔记。
    pub(crate) unreadable: Vec<PathBuf>,
}

/// 复制进库的图片：库外原图的规范路径和库内的副本。
pub type CopiedImages = Vec<(PathBuf, PathBuf)>;

/// 返回笔记 `note` 中的图片地址 `url` 指向的库外图片；不是本机图片、文件不存在或已在库
/// `root`（规范路径）之内时返回 `None`。
fn outside_image(root: &Path, note: &Path, url: &str) -> Option<PathBuf> {
    let path = local_target(Some(note), url)?;
    if !paste::is_markdown_image(&path) || !dayleaf_backend::fs::is_file(&path) {
        return None;
    }
    let path = canonical_or_lexical(&path);
    (!path.starts_with(root)).then_some(path)
}

/// 找出库 `root` 中用到库外图片的笔记，已打开的笔记以 `open` 中的内容为准。
pub(crate) fn scan_outside_images(root: &Path, open: &HashMap<PathBuf, String>) -> OutsideImages {
    let canonical_root = canonical_or_lexical(root);
    let mut visited = HashSet::from([canonical_root.clone()]);
    let (mut notes, mut images) = (Vec::new(), Vec::new());
    collect_dir(root, true, &mut visited, &mut notes, &mut images);

    let mut found = OutsideImages::default();
    for note in notes {
        if dayleaf_typst::is_typst(&note) {
            continue;
        }
        let read;
        let text = match open.get(&canonical_or_lexical(&note)) {
            Some(text) => text,
            None => match dayleaf_backend::fs::read_to_string(&note) {
                Ok(text) => {
                    read = text;
                    &read
                }
                Err(_) => {
                    found.unreadable.push(note);
                    continue;
                }
            },
        };
        let mut images = BTreeSet::new();
        readdress_images(text, &mut |url| {
            images.extend(outside_image(&canonical_root, &note, url));
            None
        });
        if !images.is_empty() {
            found.notes.push(NoteWithOutsideImages { note, images });
        }
    }
    found
}

/// 把 `images` 复制到 `folder`（有 `quality` 时压缩成 WebP），重名时另取名字，返回复制好的图片和失败的原因。
fn copy_images(
    images: BTreeSet<PathBuf>,
    folder: &Path,
    quality: Option<u8>,
) -> (CopiedImages, Vec<String>) {
    let (mut copied, mut failed) = (Vec::new(), Vec::new());
    for image in images {
        let name = display_name(&image);
        let result = dayleaf_backend::fs::read(&image).and_then(|bytes| {
            let (name, bytes) = shrink_or_keep(name.to_string(), bytes, quality);
            paste::save_image(folder, &name, &bytes)
        });
        match result {
            Ok(copy) => copied.push((image, copy)),
            Err(error) => failed.push(format!("{name}: {error}")),
        }
    }
    (copied, failed)
}

impl App {
    /// 返回各个已打开、已读入的文档的规范路径和当前内容。
    fn open_note_texts(&self) -> HashMap<PathBuf, String> {
        (self.editor.documents.iter())
            .filter(|doc| !doc.is_pending())
            .filter_map(|doc| {
                let path = canonical_or_lexical(doc.path.as_deref()?);
                Some((path, doc.text().rope()?.to_string()))
            })
            .collect()
    }

    /// 扫描当前库中用到库外图片的笔记，列出来请用户确认，确认后复制进库并改写链接。
    pub(in crate::app) fn import_outside_images(&mut self) {
        let Some(root) = self.editor.root().map(Path::to_path_buf) else {
            return;
        };
        let found = scan_outside_images(&root, &self.open_note_texts());
        if found.notes.is_empty() {
            match found.unreadable.first() {
                None => self.flash_done(t!("workspace-outside-images-none")),
                Some(note) => self.notify(
                    NoticeKind::Warning,
                    t!(
                        "workspace-outside-images-unreadable",
                        count = found.unreadable.len(),
                        name = display_name(note)
                    ),
                ),
            }
            return;
        }

        let images: BTreeSet<PathBuf> =
            (found.notes.iter().flat_map(|note| &note.images).cloned()).collect();
        let mut lines: Vec<String> = found
            .notes
            .iter()
            .take(MAX_LISTED_NOTES)
            .map(|found| {
                let note = found.note.strip_prefix(&root).unwrap_or(&found.note);
                let names: Vec<_> = found.images.iter().map(|p| display_name(p)).collect();
                format!("• {}: {}", note.display(), names.join(", "))
            })
            .collect();
        if found.notes.len() > MAX_LISTED_NOTES {
            lines.push(format!(
                "• {}",
                t!(
                    "workspace-outside-images-more",
                    count = found.notes.len() - MAX_LISTED_NOTES
                )
            ));
        }
        if let Some(note) = found.unreadable.first() {
            lines.push(t!(
                "workspace-outside-images-unreadable",
                count = found.unreadable.len(),
                name = display_name(note)
            ));
        }
        let message = t!(
            "workspace-outside-images-confirm",
            images = images.len(),
            notes = found.notes.len()
        );
        let detail = t!("workspace-outside-images-detail", list = lines.join("\n"));
        let buttons = vec![
            AlertButton::new(t!("workspace-outside-images-button")),
            AlertButton::cancel(t!("common-cancel")),
        ];
        self.show_alert(&message, &detail, buttons, None, move |index, _| {
            (index == 0).then(|| UserEvent::ImportOutsideImages(images.clone()))
        });
    }

    /// 用户确认之后，在后台把 `images` 复制进库。
    pub(in crate::app) fn copy_outside_images(&mut self, images: BTreeSet<PathBuf>) {
        let Some(root) = self.editor.root().map(Path::to_path_buf) else {
            return;
        };
        let folder = root.join(paste::ASSETS);
        let quality = self.image_quality();
        match self.link.proxy.clone() {
            Some(proxy) => dayleaf_editor::background::spawn_blocking(move || {
                let (copied, failed) = copy_images(images, &folder, quality);
                let _ = proxy.send_event(UserEvent::OutsideImagesCopied(root, copied, failed));
            }),
            None => {
                let (copied, failed) = copy_images(images, &folder, quality);
                self.link_copied_images(&root, copied, failed);
            }
        }
    }

    /// 图片已复制进库 `root`：把用到它们的笔记改为链接库内的副本，并提示结果。
    ///
    /// 没有打开的笔记先在版本历史中保留原来的内容；保留不了或写不回去时不改这篇。没有任何笔记
    /// 改成功的副本随即删除，不留下没用的文件。
    pub(in crate::app) fn link_copied_images(
        &mut self,
        root: &Path,
        copied: CopiedImages,
        mut failed: Vec<String>,
    ) {
        // 等待后台保存完成，否则读到的是旧内容。
        self.wait_for_saves();
        let canonical_root = canonical_or_lexical(root);
        let copies: HashMap<&Path, &Path> = copied
            .iter()
            .map(|(from, to)| (from.as_path(), to.as_path()))
            .collect();
        let open = self.open_note_texts();
        let escape_url = self.effective_image_escape_url();
        let history = self.local_history_root();
        let mut linked = HashSet::new();
        let mut changed = Vec::new();

        for found in scan_outside_images(root, &open).notes {
            let note = found.note;
            let opened = open.get(&canonical_or_lexical(&note));
            let Some(before) =
                (opened.cloned()).or_else(|| dayleaf_backend::fs::read_to_string(&note).ok())
            else {
                continue;
            };
            let (mut used, mut replacements) = (HashSet::new(), 0);
            let next_text = readdress_images(&before, &mut |url| {
                let copy = *copies.get(outside_image(&canonical_root, &note, url)?.as_path())?;
                used.insert(copy);
                replacements += 1;
                Some(image_link(note.parent()?, Some(root), copy, escape_url))
            });
            if replacements == 0 {
                continue;
            }
            let kept = opened.is_some()
                || (history.as_deref())
                    .is_some_and(|dir| local_history::keep_snapshot(dir, &note, &before));
            if !kept {
                failed.push(format!(
                    "{}: {}",
                    display_name(&note),
                    t!("workspace-replace-no-version")
                ));
                continue;
            }
            let edit = LinkRewriteFile {
                path: note.clone(),
                next_text,
                replacements,
            };
            match self.rewrite_note(edit) {
                Ok(true) => {
                    linked.extend(used);
                    changed.push(note);
                }
                Ok(false) => {}
                Err(error) => failed.push(format!("{}: {error}", display_name(&note))),
            }
        }

        let mut created = Vec::new();
        for (_, copy) in &copied {
            if linked.contains(copy.as_path()) {
                created.push(copy.clone());
            } else {
                let _ = dayleaf_backend::fs::remove_file(copy);
            }
        }
        let count = created.len();
        if count > 0 {
            created.push(root.join(paste::ASSETS));
            self.files_created(created);
            self.note_links_changed(true, &changed);
        }
        match failed.first() {
            None => self.flash_done(t!(
                "workspace-outside-images-done",
                images = count,
                notes = changed.len()
            )),
            Some(first) => self.notify(
                NoticeKind::Error,
                t!(
                    "workspace-outside-images-failed",
                    images = count,
                    failed = failed.len(),
                    error = first.as_str()
                ),
            ),
        }
        self.request_redraw();
    }
}
