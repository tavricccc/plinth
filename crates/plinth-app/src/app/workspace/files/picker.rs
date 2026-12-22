//! 各平台文件选择面板与窗口事件的连接。

use std::path::{Path, PathBuf};

use plinth_i18n::t;

use super::Pick;
use crate::app::App;
use crate::app::UserEvent;

/// 从系统文件选择器插入媒体时优先筛选的图片扩展名。
const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico", "avif", "heic",
];

impl App {
    /// 返回配置了且在磁盘上存在的「默认文件位置」，未配置或目录已不存在时返回 `None`。
    pub(in crate::app) fn default_file_location_dir(&self) -> Option<PathBuf> {
        self.config
            .default_file_location
            .as_deref()
            .filter(|p| !p.trim().is_empty())
            .map(PathBuf::from)
            .filter(|p| plinth_backend::fs::is_dir(p))
    }

    /// 弹出系统的打开或另存为面板，选择完成后经事件循环回到 `on_picked`。
    ///
    /// macOS 上是系统的面板；Windows 上是系统的文件对话框；其他 Unix 平台通过 XDG 桌面门户由
    /// 桌面环境显示面板（`portal.rs`），门户不可用时说明原因（`App::pick_failed`）。
    pub(in crate::app) fn pick(&mut self, kind: Pick) {
        self.pick_in_directory(kind, None);
    }

    pub(in crate::app) fn pick_in_directory(&mut self, kind: Pick, directory: Option<PathBuf>) {
        let Some(proxy) = self.link.proxy.clone() else {
            return;
        };
        // 另存为：默认使用原来的名字，从原来所在的目录开始；新文件从已打开的目录开始。
        let (name, dir) = match &kind {
            Pick::SaveAs(id) => {
                let doc = self.editor.document(*id);
                let name = self.save_as_name(*id);
                let dir = doc
                    .and_then(|d| d.path.as_ref()?.parent().map(Path::to_path_buf))
                    .or_else(|| self.editor.root().map(Path::to_path_buf))
                    .or_else(|| self.default_file_location_dir());
                (name, dir)
            }
            Pick::Export(format, id) => {
                let doc = self.editor.document(*id);
                let name = format.default_filename(doc.and_then(|d| d.path.as_deref()));
                let dir = doc
                    .and_then(|d| d.path.as_ref()?.parent().map(Path::to_path_buf))
                    .or_else(|| self.editor.root().map(Path::to_path_buf));
                (name, dir)
            }
            Pick::ExportPath(format, source_path) => {
                let name = format.default_filename(Some(source_path));
                let dir = source_path
                    .parent()
                    .map(Path::to_path_buf)
                    .or_else(|| self.editor.root().map(Path::to_path_buf));
                (name, dir)
            }
            Pick::InsertImage(id) | Pick::ReplaceImage(id, ..) | Pick::AttachFile(id) => {
                let dir = self
                    .editor
                    .document(*id)
                    .and_then(|d| d.path.as_ref()?.parent().map(Path::to_path_buf))
                    .or_else(|| self.editor.root().map(Path::to_path_buf));
                (String::new(), dir)
            }
            Pick::AddSyncFolder | Pick::Import(_) => (String::new(), None),
            Pick::DefaultFileLocation => (String::new(), self.default_file_location_dir()),
            Pick::Open | Pick::OpenFolder => (String::new(), self.default_file_location_dir()),
            Pick::AddFolder => (String::new(), None),
            Pick::MoveTo(paths) => {
                let dir = paths
                    .first()
                    .and_then(|p| p.parent().map(Path::to_path_buf))
                    .or_else(|| self.editor.root().map(Path::to_path_buf));
                (String::new(), dir)
            }
        };

        let dir = directory.or(dir);

        // 系统的对话框只能选文件或者只能选目录：「打开…」选文件，目录从「打开目录…」选。
        let title = match &kind {
            Pick::Open => t!("cmd-open-file"),
            Pick::OpenFolder => t!("cmd-open-folder"),
            Pick::AddFolder => t!("cmd-add-folder"),
            Pick::AddSyncFolder => t!("settings-sync-add-folder-btn"),
            Pick::DefaultFileLocation => t!("settings-default-file-location-choose"),
            Pick::Import(..) => t!("menu-import-group"),
            Pick::SaveAs(_) => t!("cmd-save-as"),
            Pick::Export(..) | Pick::ExportPath(..) => t!("menu-export-group"),
            Pick::InsertImage(_) => t!("preview-slash-image"),
            Pick::ReplaceImage(..) => t!("preview-image-replace"),
            Pick::AttachFile(_) => t!("preview-slash-file"),
            Pick::MoveTo(_) => t!("menu-move-to"),
        };
        // 对话框的标题不带省略号；挂在窗口上，打开期间窗口不响应。
        let mut dialog = rfd::FileDialog::new().set_title(title.trim_end_matches('…'));
        if matches!(kind, Pick::InsertImage(_) | Pick::ReplaceImage(..)) {
            dialog = dialog.add_filter("Images", IMAGE_EXTENSIONS);
        }
        if let Pick::Export(format, _) | Pick::ExportPath(format, _) = kind {
            dialog = dialog.add_filter(
                format.extension().to_ascii_uppercase(),
                &[format.extension()],
            );
        }
        if let Pick::Import(format) = kind {
            match format {
                crate::app::import::ImportFormat::Docx => {
                    dialog = dialog.add_filter("Word", &["docx", "docm"]);
                }
                crate::app::import::ImportFormat::MarkdownFolder => {}
                _ => {
                    dialog = dialog.add_filter(
                        "Import",
                        &[
                            "zip", "docx", "docm", "md", "markdown", "html", "htm", "epub",
                        ],
                    );
                }
            }
        }
        if let Some(window) = &self.window.handle {
            dialog = dialog.set_parent(&**window);
        }
        if let Some(dir) = &dir {
            dialog = dialog.set_directory(dir);
        }
        // 对话框有自己的消息循环，在后台线程上等待关闭，事件循环正常运行。
        std::thread::spawn(move || {
            let path = match &kind {
                Pick::Open
                | Pick::InsertImage(_)
                | Pick::ReplaceImage(..)
                | Pick::AttachFile(_) => dialog.pick_file(),
                Pick::OpenFolder
                | Pick::AddFolder
                | Pick::AddSyncFolder
                | Pick::DefaultFileLocation
                | Pick::MoveTo(_)
                | Pick::Import(crate::app::import::ImportFormat::MarkdownFolder) => {
                    dialog.pick_folder()
                }
                Pick::Import(_) => dialog.pick_file(),
                Pick::SaveAs(_) | Pick::Export(..) | Pick::ExportPath(..) => {
                    dialog.set_file_name(&name).save_file()
                }
            };
            let _ = proxy.send_event(UserEvent::Picked(kind, path));
        });
    }
}
