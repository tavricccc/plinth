//! 状态栏的路径：每一段都可以点击，点击后列出该目录的内容，子目录可逐级展开。

use std::path::{Path, PathBuf};

use dayleaf_editor::{EntryKind, keypath, list_dir};
use dayleaf_i18n::t;

use super::*;

/// 目录菜单最多列出的项数（项，经验值）。
///
/// 目录内的项过多（例如 `node_modules`）时，菜单难以浏览，构建开销也随之增大；超出的部分
/// 以一条说明文字代替。
const FOLDER_MENU_MAX: usize = 300;

/// 菜单项文字起点到菜单项左边缘的距离（逻辑像素，经验值）。
///
/// 菜单项左侧是打勾标记所在的列。弹出菜单时，位置向左偏移此距离，使打勾项的文字大致对准
/// 被点击的路径段。
pub(super) const MENU_TITLE_INSET: f32 = 21.0;

/// 状态栏路径中的一段。
pub struct Crumb {
    /// 这一段显示的名称。
    pub name: String,
    /// 这一段对应的目录或文件。
    ///
    /// 未命名的文件为 `None`，不可点击。
    pub path: Option<PathBuf>,
}

/// 目录菜单中的一项。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderEntry {
    /// 一个文件或子目录。
    Item {
        /// 显示名。
        name: String,
        /// 完整路径。
        path: PathBuf,
        /// 是文件还是目录。
        kind: EntryKind,
        /// 是否为当前文件，或当前文件的某一级上层目录。
        checked: bool,
    },
    /// 目录与文件之间的分隔线。
    Separator,
    /// 灰色的说明文字：空目录、读取失败，或项数过多未全部列出。
    Note(String),
}

/// 返回目录 `dir` 在目录菜单中的菜单项。
///
/// 隐藏规则和排序与文件树相同，目录与文件之间加一条分隔线。读取失败、空目录，
/// 以及项数超过 [`FOLDER_MENU_MAX`] 时，以 [`FolderEntry::Note`] 说明。`current` 为当前文件的路径，
/// 用于标记打勾的项。
pub fn folder_entries(dir: &Path, current: &Path) -> Vec<FolderEntry> {
    let children = match list_dir(dir) {
        Ok(children) => children,
        Err(e) => {
            let note = t!("workspace-breadcrumb-read-failed", error = e.to_string());
            return vec![FolderEntry::Note(note)];
        }
    };
    if children.is_empty() {
        return vec![FolderEntry::Note(
            t!("workspace-breadcrumb-empty").to_owned(),
        )];
    }

    let shown = &children[..children.len().min(FOLDER_MENU_MAX)];
    let mut entries = Vec::with_capacity(shown.len() + 3);
    for (i, child) in shown.iter().enumerate() {
        if i > 0 && child.kind == EntryKind::File && shown[i - 1].kind == EntryKind::Dir {
            entries.push(FolderEntry::Separator);
        }
        entries.push(FolderEntry::Item {
            name: child.name.clone(),
            path: child.path.clone(),
            kind: child.kind,
            checked: current.starts_with(&child.path),
        });
    }
    if children.len() > shown.len() {
        entries.push(FolderEntry::Separator);
        let rest = children.len() - shown.len();
        entries.push(FolderEntry::Note(t!(
            "workspace-breadcrumb-more",
            count = rest
        )));
    }
    entries
}

/// 返回点击路径中 `crumb` 一段时应列出的目录。
///
/// 目录段列出该目录自身，当前文件段（`crumb == current`）列出该文件所在的目录；文件没有
/// 上级目录时返回 `None`。
fn crumb_folder<'a>(crumb: &'a Path, current: &Path) -> Option<&'a Path> {
    if crumb == current {
        crumb.parent()
    } else {
        Some(crumb)
    }
}

impl App {
    /// 返回当前文件在状态栏上显示的路径段；没有活动文档时返回空列表。
    ///
    /// 文件在已打开的目录内时，从目录名开始逐级列出；不在目录内时为单独一段（主目录显示为 `~`）；
    /// 未命名的文件只有名字一段。
    pub(crate) fn crumbs(&self) -> Vec<Crumb> {
        let Some(doc) = self.editor.active() else {
            return Vec::new();
        };

        // 差异标签没有自己的文件，按它比较的文件显示路径。
        let compared = doc
            .diff
            .as_deref()
            .and_then(|v| v.new.path.clone().or_else(|| v.old.path.clone()));
        match (&doc.path.clone().or(compared), &self.editor.workspace) {
            (Some(path), Some(ws)) if path.starts_with(&ws.root) => {
                let mut at = ws.root.clone();
                let mut crumbs = vec![Crumb {
                    name: ws.name.clone(),
                    path: Some(at.clone()),
                }];
                for part in path.strip_prefix(&ws.root).into_iter().flat_map(Path::iter) {
                    at.push(part);
                    crumbs.push(Crumb {
                        name: part.to_string_lossy().into_owned(),
                        path: Some(at.clone()),
                    });
                }
                crumbs
            }
            (Some(path), _) => vec![Crumb {
                name: dayleaf_editor::display_path(path, None),
                path: Some(path.clone()),
            }],
            (None, _) => vec![Crumb {
                name: doc.name().into_owned(),
                path: None,
            }],
        }
    }

    /// 返回配置文件（JSON、YAML、TOML）中光标所在的键路径，显示在状态栏路径之后。
    ///
    /// 不是这三种语言、文件超过 `KEY_PATH_MAX` 字节，或光标不在键内时返回 `None`。结果按（文档、
    /// 版本号、光标位置）缓存，三者都不变时不重新计算；JSON 沿用上一次的扫描记录继续扫描
    /// （`KeyPathScan`）。
    pub(crate) fn key_path(&mut self) -> Option<String> {
        let doc = self.editor.active()?;
        let language = doc.highlighter.language().id;
        if !matches!(language, "json" | "yaml" | "toml") {
            return None;
        }
        let rope = doc.text().rope()?;
        if rope.len_bytes() > keypath::KEY_PATH_MAX {
            return None;
        }
        let key = (doc.id, doc.revision, doc.selection.head);
        if let Some((cached, path)) = &self.key_path.cache
            && *cached == key
        {
            return path.clone();
        }
        let pos = doc.selection.head;
        let segments = if language == "json" {
            let scan = match &mut self.key_path.scan {
                Some((id, scan)) if *id == doc.id => scan,
                slot => &mut slot.insert((doc.id, keypath::KeyPathScan::default())).1,
            };
            scan.json(rope, pos)
        } else {
            keypath::key_path(rope, language, pos)
        };
        let path = keypath::format(&segments);
        let path = (!path.is_empty()).then_some(path);
        self.key_path.cache = Some((key, path.clone()));
        path
    }

    /// 处理对路径第 `index` 段（从 0 起）的点击：弹出该段的目录菜单。
    ///
    /// 当前文件及其上层目录项打勾，打勾项对准被点击的段；子目录展开时才读内容。在菜单中选中
    /// 文件时打开它（`PopupRow::Entry`）。
    pub(in crate::app) fn open_crumb_menu(&mut self, index: usize) {
        let Some(current) = self.editor.active().and_then(|d| d.path.clone()) else {
            return;
        };
        let Some(path) = self.crumbs().into_iter().nth(index).and_then(|c| c.path) else {
            return;
        };
        let Some(dir) = crumb_folder(&path, &current) else {
            return;
        };
        let Some(&(rect, _)) = self.hits.crumbs.iter().find(|&&(_, i)| i == index) else {
            return;
        };

        let top_crumb = rect.y < self.layout.window.h * 0.5;
        // 打勾那一行的文字对准被点击的段：文字前面是打勾和图标两列；顶部面包屑则向下展开。
        let (at, flags) = if top_crumb {
            ((rect.x - POPUP_TEXT_X, rect.bottom() + 4.0), (false, false))
        } else {
            (
                (rect.x - POPUP_TEXT_X, rect.y + rect.h / 2.0),
                (true, false),
            )
        };
        let mut popup = PopupMenu::new(folder_rows(dir, &current), at, flags);
        popup.current = Some(current);
        self.overlays.context_menu = Some(ContextMenu {
            target: crate::app::input::context_menu::MenuTarget::Folder,
            entries: Vec::new(),
            popup: Some(popup),
        });
        self.overlays.menu_button = Some(MenuButton::Crumb(index));
        self.set_hover(Hover::None);
        self.request_redraw();
    }
}

/// 状态栏键路径的缓存与扫描记录。
#[derive(Default)]
pub struct KeyPath {
    /// 状态栏上键路径的缓存，键为（文档、版本号、光标位置）。
    pub(in crate::app) cache: Option<((DocumentId, u64, usize), Option<String>)>,
    /// 当前文档 JSON 键路径的扫描记录；切换文档后重新扫描。
    pub(in crate::app) scan: Option<(DocumentId, dayleaf_editor::keypath::KeyPathScan)>,
}
