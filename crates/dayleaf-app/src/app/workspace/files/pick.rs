//! 系统文件面板的回调处理：路径选中、导入/导出/保存续接与门户失败提示。

use super::*;

impl App {
    /// 处理系统面板的选择结果：`path` 为选中的路径，用户取消时为 `None`。
    pub(in crate::app) fn on_picked(&mut self, kind: Pick, path: Option<PathBuf>) {
        // 关闭流程中的「保存」在等待这次另存为：保存成功后继续处理剩下的文档；
        // 取消或保存失败时放弃整个关闭。
        let continuation = match kind {
            Pick::SaveAs(_) => self.closing.continuation.take(),
            Pick::AddSyncFolder
            | Pick::DefaultFileLocation
            | Pick::Export(..)
            | Pick::ExportPath(..)
            | Pick::Import(..)
            | Pick::MoveTo(_) => None,
            Pick::Open
            | Pick::OpenFolder
            | Pick::AddFolder
            | Pick::InsertImage(_)
            | Pick::ReplaceImage(..)
            | Pick::AttachFile(_) => None,
        };

        let batch_draft =
            matches!(kind, Pick::SaveAs(id) if self.disk.save_all_drafts.front() == Some(&id));
        let Some(path) = path else {
            if batch_draft {
                self.disk.save_all_drafts.clear();
            }
            return;
        };

        match kind {
            Pick::Open => {
                self.open_path(&path);
                self.note_opened_file(&path);
            }
            Pick::OpenFolder => self.open_path(&path),
            Pick::AddSyncFolder => self.add_sync_folder(&path),
            Pick::DefaultFileLocation => self.set_default_file_location(Some(path)),
            Pick::AddFolder => self.add_folder(&path),
            Pick::InsertImage(id) | Pick::AttachFile(id) => {
                if self.editor.active().is_none_or(|d| d.id != id) {
                    let Some(index) = self.editor.documents.iter().position(|d| d.id == id) else {
                        return;
                    };
                    self.show_document(index);
                }
                self.focus = Focus::Editor;
                if self.markdown_live() {
                    self.start_live_editing();
                }
                self.insert_picked_file(&path);
                if self.markdown_live() {
                    self.finish_live_edit();
                }
            }
            Pick::ReplaceImage(id, expected_rev, start, end) => {
                self.replace_picked_image(id, expected_rev, start, end, &path);
            }
            Pick::SaveAs(id) => {
                let saved = self.save_document(id, Some(path));
                if saved && let Some(prompt) = continuation {
                    self.save_then_close(prompt);
                }
                if batch_draft {
                    if saved {
                        self.disk.save_all_drafts.pop_front();
                        self.pick_next_draft();
                    } else {
                        self.disk.save_all_drafts.clear();
                    }
                }
            }
            Pick::Export(format, id) => {
                self.finish_export(format, id, path);
            }
            Pick::ExportPath(format, source_path) => {
                self.finish_export_path(format, source_path, path);
            }
            Pick::Import(format) => {
                self.finish_import(format, path);
            }
            Pick::MoveTo(paths) => {
                self.move_paths_to_dir(paths, path);
            }
        }

        self.request_redraw();
    }
}
