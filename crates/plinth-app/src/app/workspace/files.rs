//! 文件的打开与保存、文档的切换，以及无法打开的文件在编辑区给出的操作。
//!
//! 系统文件面板由 [`Pick`] 描述用途，[`App::pick`] 弹出，选择结果经事件循环回到
//! [`App::on_picked`]。保存有界面线程与后台两条路径，后台保存见 `background_save.rs`。

use std::collections::VecDeque;
use std::io;

use web_time::{Duration, Instant};

use plinth_config::AutoSave;
use plinth_i18n::t;

use super::*;
use crate::system;

mod naming;
mod pick;
mod picker;

#[cfg(test)]
pub(crate) use naming::suggested_markdown_stem;

/// 写作窗口从第一次修改计时；其他窗口在「停止输入后」从最后一次修改计时。
const AUTO_SAVE_DELAY: Duration = Duration::from_secs(1);

/// 不在任何窗格里显示、没有未保存修改的文档最多留多少个（个，经验值），超出时关掉最久没用的。
const MAX_BACKGROUND: usize = 30;

/// 自动保存的时机（见 [`App::auto_save_tick`]）。
#[derive(Debug, Default)]
pub(crate) struct AutoSaveWatch {
    /// 上次检查时的焦点。
    focus: Option<Focus>,
    /// 等待保存的文档（标识和版本号）和到期时刻。
    due: Option<(Vec<(DocumentId, u64)>, Instant)>,
    /// 上次保存时的文档和版本号。
    pub(in crate::app) tried: Vec<(DocumentId, u64)>,
}

/// A batch keeps the workspace's saves in sequence until background writes release the lock.
#[derive(Default)]
pub(in crate::app) struct SaveBatch {
    files: VecDeque<DocumentId>,
    conflicts: usize,
}

/// 系统文件对话框的用途。
#[derive(Debug, Clone)]
pub enum Pick {
    /// 可选择文件和目录（`⌘O`）。
    Open,
    /// 只能选择目录。
    OpenFolder,
    /// 安装主题清单所在的本机主题包。
    #[cfg(not(target_arch = "wasm32"))]
    InstallTheme,
    /// 把文档另存为，参数为要保存的文档。
    SaveAs(DocumentId),
    /// Export a document to the given target format and save path.
    #[cfg(not(target_arch = "wasm32"))]
    Export(crate::app::export::ExportFormat, DocumentId),
    /// Export an arbitrary Markdown file path in the tree to the given target format and save path.
    #[cfg(not(target_arch = "wasm32"))]
    ExportPath(crate::app::export::ExportFormat, PathBuf),
    /// Import notes from a file, archive, or folder using the specified importer mode.
    #[cfg(not(target_arch = "wasm32"))]
    Import(crate::app::import::ImportFormat),
    /// 选择要加为附加目录的目录。
    AddFolder,
    /// Choose a destination directory for moving selected files or folders.
    #[cfg(not(target_arch = "wasm32"))]
    MoveTo(Vec<PathBuf>),
    /// 选择要加入「常用文件夹与同步」列表的目录。
    #[cfg(not(target_arch = "wasm32"))]
    AddSyncFolder,
    /// 选择「默认文件位置」设置项指向的目录。
    #[cfg(not(target_arch = "wasm32"))]
    DefaultFileLocation,
    /// 在 Markdown 文档中插入图片或媒体文件。
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    InsertImage(DocumentId),
    /// 替换 Markdown 文档中指定范围内的图片（文档、版本号、所在块字节起止）。
    ReplaceImage(DocumentId, u64, usize, usize),
    /// 在 Markdown 文档中附加任意文件。
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    AttachFile(DocumentId),
}

/// 无法打开的文件在编辑区中给出的操作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceholderAction {
    /// 以文本方式打开二进制文件，只读。
    OpenAsText,
    /// 读取失败时重试。
    Retry,
    /// 用系统默认应用打开。
    OpenWithDefaultApp,
    /// 在系统文件管理器中显示。
    Reveal,
    /// SVG 预览无法绘制时切回源代码。
    ShowSource,
    /// 阅读标签的内容未能取回时，在浏览器中查看。
    OpenInBrowser,
}

impl App {
    /// 打开文件或目录 `path`（拖入窗口的，或在「打开」面板中选择的）。
    ///
    /// 无法打开的文件在编辑区中说明原因；只打开该文件，还没有打开目录时不把它所在的目录当作
    /// 项目打开（那可能是「下载」或主目录）。目录见 [`Self::open_folder`]。
    pub(crate) fn open_path(&mut self, path: &Path) {
        self.open_file(path);
    }

    /// 从窗口外打开了文件 `path`（命令行、文件管理器、程序坞、拖入、「打开」面板）：记入最近
    /// 打开的文件；目录不记。
    pub(in crate::app) fn note_opened_file(&mut self, path: &Path) {
        let path = plinth_config::files::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        if self.is_folder(&path) || !self.may_be_file(&path) {
            return;
        }
        self.remember_recent_file(&path);
    }

    /// 返回 `path` 作为操作目标时的目录：目录取它自己，文件取所在的目录。
    pub(in crate::app) fn folder_of(&self, path: &Path) -> PathBuf {
        if self.is_folder(path) {
            path.to_path_buf()
        } else {
            path.parent().unwrap_or(path).to_path_buf()
        }
    }

    /// `path` 是否目录。
    pub(in crate::app) fn is_folder(&self, path: &Path) -> bool {
        plinth_backend::fs::is_dir(path)
    }

    /// `path` 是否可以当作文件打开。
    pub(in crate::app) fn may_be_file(&self, path: &Path) -> bool {
        plinth_backend::fs::is_file(path)
    }

    /// `path` 是否存在。
    pub(in crate::app) fn may_exist(&self, path: &Path) -> bool {
        plinth_backend::fs::exists(path)
    }

    /// 打开文件或目录 `path`：文件显示在前台窗格，原来的文档留在后台。
    pub(in crate::app) fn open_file(&mut self, path: &Path) {
        if self.is_folder(path) {
            self.open_folder(path);
            return;
        }

        self.leave_area_page();
        let was_start_home = self.is_start_home();
        self.auto_save_active();
        self.editor.open_tab(path);
        self.load_active_in_background();
        self.focus = Focus::Editor;
        self.note_recent_file();
        self.release_background();
        if was_start_home && self.state.sidebar_outline && self.outline_view_available() {
            self.restore_sidebar_view();
            if self.editor.workspace.is_none() && self.active_is_markdown() {
                self.panels.sidebar.visible = true;
                self.panels.sidebar.motion = None;
            }
        }
        self.relayout();
        self.reveal_active();
        self.announce_readonly();
        self.ensure_caret_visible();
        self.reset_blink();
        self.remember_workspace_visit();
        self.prepare_previews_after_switch(None);
        self.request_redraw();
    }

    /// 关掉后台里很久没用的文档，长时间使用时内存不会一直增加；未保存的一律留着
    /// （见 [`plinth_editor::Editor::release_old`]）。
    pub(in crate::app) fn release_background(&mut self) {
        let saving = &self.disk.saves.running;
        let released = (self.editor).release_old(MAX_BACKGROUND, |doc| saving.contains(&doc.id));
        for doc in released {
            self.forget_document(doc.id);
        }
    }

    pub(in crate::app) fn flush_writing_document(&mut self, id: DocumentId) -> bool {
        self.wait_for_save(id);
        let Some(doc) = self.editor.document_mut(id) else {
            return true;
        };
        if doc.is_dirty() && (doc.in_conflict() || doc.check_overwrite()) {
            return false;
        }
        if doc.is_dirty() && (doc.path.is_none() || doc.deleted_on_disk()) {
            let name = doc.name().into_owned();
            self.notify(
                NoticeKind::Warning,
                t!("workspace-notebook-switch-unsaved", name = name),
            );
            return false;
        }
        // The regular save path reports I/O errors without stealing focus on conflicts.
        !doc.is_dirty() || self.write_document(id, None, true)
    }

    /// 在 `from`（文件或目录）移到 `to` 之后，同步更新各处的记录。
    ///
    /// 已打开的文档、`⌘P` 面板的最近文件、已关闭标签（`⇧⌘T`）的记录和后退前进历史都换成新路径；
    /// `⌘P` 的文件表只更新 `from` 和 `to` 这两项；全局搜索结果重新搜索。
    pub(in crate::app) fn paths_moved(&mut self, from: &Path, to: &Path) {
        self.editor.moved(from, to);
        self.invalidate_flat_notes();
        let relocate = |path: &mut PathBuf| {
            if let Ok(rest) = path.strip_prefix(from) {
                *path = if rest.as_os_str().is_empty() {
                    to.to_path_buf()
                } else {
                    to.join(rest)
                };
            }
        };
        let pin_relocated = self
            .editor
            .workspace
            .as_mut()
            .is_some_and(|ws| ws.relocate_pinned_notes(from, to))
            || self
                .editor
                .workspace
                .as_ref()
                .is_some_and(|ws| ws.pinned_notes().iter().any(|pin| pin.starts_with(to)));
        self.history.files.iter_mut().for_each(relocate);
        if self
            .state
            .recent_files
            .iter()
            .any(|path| path.starts_with(from))
        {
            self.update_state(|state| state.recent_files.iter_mut().for_each(relocate));
        }
        self.history.closed.iter_mut().for_each(|entry| {
            if let super::ClosedContent::File(path) = &mut entry.content {
                relocate(path);
            }
        });
        self.jumps.navigation.relocate(from, to);
        self.jumps.paths.relocate(from, to);
        self.relocate_workspace_references(from, to);
        if pin_relocated {
            self.sync_workspace_pins();
            self.remember_session();
        }
        let moved = vec![from.to_path_buf(), to.to_path_buf()];
        self.notebook_search_changed(false, &moved);
        self.picker_touched(moved);
        self.files_changed_under_results();
    }

    /// 别的窗口把 `from` 移到了 `to`（在那里粘贴了本窗口中剪切的文件）：更新打开的文件、
    /// 最近的文件和文件树。
    pub(crate) fn moved_elsewhere(&mut self, from: &Path, to: &Path) {
        self.paths_moved(from, to);
        if let Some(ws) = self.editor.workspace.as_mut()
            && ws.refresh_paths(&[from.to_path_buf(), to.to_path_buf()])
        {
            self.relayout();
        }
        self.request_redraw();
    }

    /// 把当前标签设为只读或恢复为可以编辑；因自身的状态而只读的标签给出原因。
    pub(in crate::app) fn toggle_read_only(&mut self) {
        let Some(doc) = self.editor.active() else {
            return;
        };
        match doc.unwritable_reason() {
            Some(reason) => self.flash(reason),
            None => self.set_read_only(doc.id, !doc.is_locked()),
        }
    }

    /// 把文档 `id` 设为只读（`on`）或恢复为可以编辑，并记入会话。
    pub(in crate::app) fn set_read_only(&mut self, id: DocumentId, on: bool) {
        let Some(doc) = self.editor.document_mut(id) else {
            return;
        };
        doc.set_locked(on);
        self.remember_session();
        self.request_redraw();
    }

    /// 把窗口里的全部标签设为只读（`on`）或恢复，并记入会话。
    pub(in crate::app) fn set_read_only_all(&mut self, on: bool) {
        self.editor.set_all_locked(on);
        self.remember_session();
        self.request_redraw();
    }

    /// 当前文档只读时，在状态栏说明原因；无法打开的文件已在编辑区说明，不重复提示。
    pub(in crate::app) fn announce_readonly(&mut self) {
        if let Some(reason) = self
            .editor
            .active()
            // 尚未读取完成的文档不提示：读取完成后再判断（`loading.rs`）。
            .filter(|d| d.shows_text() && !d.is_pending())
            .and_then(|d| d.unwritable_reason())
        {
            self.flash(reason);
        }
    }

    /// 当前标签的编辑区是否显示文本（不是图片、无法打开的文件或 SVG、Markdown 的预览）。
    pub(in crate::app) fn active_shows_text(&self) -> bool {
        self.editor.active().is_some_and(|d| d.shows_text())
    }

    /// 执行无法打开的文件或空窗格在编辑区中的按钮操作 `action`。
    pub(in crate::app) fn run_placeholder_action(&mut self, action: PlaceholderAction) {
        let Some(index) = self.editor.active else {
            return;
        };
        // 「更新日志」标签没有对应的文件：重新取回或在浏览器中查看。
        if self.is_release_notes_tab(index) {
            match action {
                PlaceholderAction::Retry => self.reload_release_notes(),
                PlaceholderAction::OpenInBrowser => self.open_release_notes_page(),
                _ => {}
            }
            return;
        }
        let Some(path) = self.editor.documents[index].path.clone() else {
            return;
        };

        match action {
            PlaceholderAction::ShowSource => self.toggle_preview(),
            PlaceholderAction::OpenAsText | PlaceholderAction::Retry => {
                let as_text = action == PlaceholderAction::OpenAsText;
                // 读好后由 `poll_loads` 换入标签并提示只读的原因。
                if self.editor.reopen(index, as_text) {
                    self.load_active_in_background();
                }
            }
            PlaceholderAction::OpenWithDefaultApp => {
                if let Err(e) = system::open_with_default_app(&path) {
                    self.notify(
                        NoticeKind::Error,
                        t!("workspace-open-default-app-failed", error = e.to_string()),
                    );
                }
            }
            PlaceholderAction::Reveal => self.reveal_in_file_manager(&path),
            PlaceholderAction::OpenInBrowser => {}
        }

        self.relayout();
        self.request_redraw();
    }

    /// 在系统文件管理器中显示 `path`；失败时提示原因。
    pub(in crate::app) fn reveal_in_file_manager(&mut self, path: &Path) {
        if let Err(e) = system::reveal_in_file_manager(path) {
            self.notify(
                NoticeKind::Error,
                t!(
                    "workspace-reveal-failed",
                    action = system::reveal_label(),
                    error = e.to_string()
                ),
            );
        }
    }

    /// 在前台窗格显示第 `index` 个文档；下标超出范围时不处理。
    pub(in crate::app) fn show_document(&mut self, index: usize) {
        if index >= self.editor.documents.len() {
            return;
        }
        self.leave_area_page();
        if self.editor.active != Some(index) {
            self.auto_save_active();
        }
        self.editor.activate(index);
        self.load_active_in_background();
        self.focus = Focus::Editor;
        self.note_recent_file();
        self.release_background();
        self.relayout();
        self.reveal_active();
        self.remember_workspace_visit();
        self.prepare_previews_after_switch(None);
        self.request_redraw();
    }

    /// 新建未命名笔记，直接在排版视图里放好光标；写作工作区下优先在当前目录建文件。
    pub(in crate::app) fn new_file(&mut self) {
        if self.writing_workspace()
            && let Some(dir) = self.current_note_dir()
            && self.create_note_in_dir(dir)
        {
            return;
        }
        self.leave_area_page();
        self.auto_save_active();
        self.editor.new_untitled_note();
        self.release_background();
        if self.config.markdown_new_doc_default_h1 == Some(true)
            && self.active_is_markdown()
            && self
                .editor
                .active()
                .is_some_and(|doc| doc.text().rope().is_some_and(|r| r.len_chars() == 0))
        {
            self.run(Command::Insert("# ".into()));
        }
        self.focus = Focus::Editor;
        self.relayout();
        if self.markdown_live() {
            self.start_live_editing();
            self.reset_blink();
        }
        self.request_redraw();
    }

    /// 按纯 `.md` 模板内容新建未命名笔记。
    pub(in crate::app) fn new_file_from_template(&mut self, content: &str) {
        self.leave_area_page();
        self.auto_save_active();
        self.editor.new_untitled_note();
        self.release_background();
        if !content.is_empty() {
            self.run_source_edit(plinth_editor::Command::Insert(content.to_owned()));
            if let Some(doc) = self.editor.active_mut() {
                doc.selection = plinth_core::Selection::point(0);
                doc.history.seal();
            }
        }
        self.focus = Focus::Editor;
        self.relayout();
        if self.markdown_live() {
            self.start_live_editing();
            self.reset_blink();
        }
        self.request_redraw();
    }

    /// 返回新建笔记应落入的目录：正在浏览书库子目录时取该子目录，否则取当前文档所在的
    /// 工作区子目录，最后回退到工作区根目录；无工作区时返回 `None`。
    pub(in crate::app) fn current_note_dir(&self) -> Option<PathBuf> {
        let root = self.editor.root()?;
        let root_canon =
            plinth_config::files::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        if self.library_shown()
            && let Some(folder) = self.library.folder.as_deref()
        {
            let folder_canon =
                plinth_config::files::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
            if folder_canon.starts_with(&root_canon) {
                return Some(folder_canon);
            }
        }
        if let Some(dir) = self
            .editor
            .active()
            .and_then(|doc| doc.path.as_deref())
            .and_then(Path::parent)
        {
            let dir_canon =
                plinth_config::files::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
            if dir_canon.starts_with(&root_canon) {
                return Some(dir_canon);
            }
        }
        if let Some(ws) = self.editor.workspace.as_ref() {
            let dir = ws.target_dir();
            let dir_canon =
                plinth_config::files::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
            if dir_canon.starts_with(&root_canon) {
                return Some(dir_canon);
            }
        }
        Some(root_canon)
    }

    /// 直接在 `dir` 中创建一篇空笔记（默认扩展名由 `files.defaultExtension` 决定）并在编辑区打开。
    pub(in crate::app) fn create_note_in_dir(&mut self, dir: PathBuf) -> bool {
        self.create_note_with(dir, None, &[])
    }

    /// Like [`Self::create_note_in_dir`], for a note named `stem` that already says `contents`. A
    /// number is added when the name is taken.
    pub(in crate::app) fn create_note_with(
        &mut self,
        dir: PathBuf,
        stem: Option<&str>,
        contents: &[u8],
    ) -> bool {
        let Some(root) = self.editor.root().map(Path::to_path_buf) else {
            return false;
        };
        let default_ext = self.default_file_extension().dot_ext();
        let created = (|| {
            let root = plinth_config::files::canonicalize(&root)?;
            let dir = plinth_config::files::canonicalize(&dir)?;
            if !dir.starts_with(&root) {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            for n in 1..=1000 {
                let name = match (stem, n) {
                    (Some(stem), 1) => format!("{stem}{default_ext}"),
                    (Some(stem), _) => format!("{stem} {n}{default_ext}"),
                    (None, 1) => format!("untitled{default_ext}"),
                    (None, _) => format!("untitled-{n}{default_ext}"),
                };
                match plinth_editor::create_at(&root, &dir, &name, EntryKind::File, contents) {
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                    result => return result,
                }
            }
            Err(io::Error::from(io::ErrorKind::AlreadyExists))
        })();
        match created {
            Ok(path) => {
                if let Some(ws) = &mut self.editor.workspace {
                    ws.created(&path);
                }
                self.picker_touched(vec![path.clone()]);
                self.library_paths_changed(false, std::slice::from_ref(&path));
                self.open_path_then(&path, |app| {
                    if app.markdown_live() {
                        app.start_live_editing();
                        app.reset_blink();
                    }
                });
                true
            }
            Err(error) => {
                self.flash(t!(
                    "workspace-library-create-failed",
                    error = error.to_string()
                ));
                false
            }
        }
    }

    /// 保存当前文档（`⌘S`）。
    ///
    /// 未命名的文档弹出「另存为」面板；开启了「保存时格式化」时先格式化再保存。
    pub(in crate::app) fn save_active(&mut self) {
        let Some(doc) = self.editor.active() else {
            return;
        };
        let id = doc.id;

        if doc.title.is_some() {
            // 格式化工具的输出标签只用于查看，不可保存。
            if let Some(reason) = doc.unwritable_reason() {
                self.flash(reason);
            }
        } else if doc.path.is_none() {
            self.pick(Pick::SaveAs(id));
        } else if !self.confirm_overwrite(id) && !self.confirm_recreate_deleted(id) {
            self.save_by_id(id);
        }
    }

    pub(in crate::app) fn save_all(&mut self) {
        if self.disk.save_all.is_some()
            || !self.disk.save_all_drafts.is_empty()
            || self.closing.continuation.is_some()
        {
            return;
        }
        let mut batch = SaveBatch::default();
        for doc in self
            .editor
            .documents
            .iter()
            .filter(|doc| doc.is_dirty() && doc.unwritable_reason().is_none())
        {
            if doc.path.is_some() {
                batch.files.push_back(doc.id);
            } else if self.window.handle.is_some() {
                self.disk.save_all_drafts.push_back(doc.id);
            }
        }
        self.disk.save_all = Some(batch);
        self.advance_save_all();
    }

    pub(in crate::app) fn advance_save_all(&mut self) {
        // Tests and some hosts complete a save inline. Taking the batch keeps its position through
        // callbacks that could otherwise reenter this loop.
        let Some(mut batch) = self.disk.save_all.take() else {
            return;
        };
        loop {
            if !self.disk.saves.running.is_empty() || self.overlays.alert.is_some() {
                self.disk.save_all = Some(batch);
                return;
            }
            let Some(id) = batch.files.pop_front() else {
                break;
            };
            let Some(doc) = self.editor.document_mut(id).filter(|doc| {
                doc.path.is_some() && doc.is_dirty() && doc.unwritable_reason().is_none()
            }) else {
                continue;
            };
            if doc.check_overwrite() {
                batch.conflicts += 1;
            } else {
                self.save_by_id(id);
            }
        }
        if batch.conflicts > 0 {
            self.notify(
                NoticeKind::Warning,
                t!("workspace-save-all-conflicts", count = batch.conflicts),
            );
        }
        self.pick_next_draft();
    }

    fn pick_next_draft(&mut self) {
        while let Some(&id) = self.disk.save_all_drafts.front() {
            if self
                .editor
                .document(id)
                .is_some_and(|doc| doc.path.is_none() && doc.is_dirty())
            {
                self.pick(Pick::SaveAs(id));
                return;
            }
            self.disk.save_all_drafts.pop_front();
        }
    }

    /// 保存有路径的文档 `id`。
    ///
    /// 不检查磁盘冲突，调用方已确认可以覆盖。
    pub(in crate::app) fn save_by_id(&mut self, id: DocumentId) {
        self.write_document_with(id, None, false, true);
    }

    /// 返回当前生效的自动保存模式：未显式配置时默认在停止输入后自动保存。
    pub(crate) fn effective_auto_save(&self) -> AutoSave {
        self.config.auto_save.unwrap_or(AutoSave::AfterDelay)
    }

    /// 事件循环空闲时调用：焦点离开编辑区（例如切到文件树）时保存当前文档；「停止输入后」时，有
    /// 修改的文档在最后一次修改 [`AUTO_SAVE_DELAY`] 之后保存。返回下一次需要调用的时刻。
    pub(in crate::app) fn auto_save_tick(&mut self, now: Instant) -> Option<Instant> {
        if self.frame.bench.silent() {
            return None;
        }
        // 查找条和跳转条在编辑区之内，不算离开。
        let left = self.auto_save_watch.focus == Some(Focus::Editor)
            && !matches!(
                self.focus,
                Focus::Editor | Focus::Search | Focus::Replace | Focus::Prompt
            );
        self.auto_save_watch.focus = Some(self.focus);
        if left {
            self.auto_save_active();
        }

        let writing = self.writing_workspace();
        let auto_save = self.effective_auto_save();
        let watch = &mut self.auto_save_watch;
        if auto_save != AutoSave::AfterDelay {
            watch.due = None;
            return None;
        }
        let dirty: Vec<(DocumentId, u64)> = (self.editor.documents.iter())
            .filter(|doc| doc.is_dirty() && !doc.in_conflict())
            .filter(|doc| !writing || doc.path.is_some())
            .map(|doc| (doc.id, doc.revision))
            .collect();
        // 保存过而没有保存成功的（只读、已删除、没有路径）不每隔一段时间重试，再修改后再保存。
        if dirty.is_empty() || dirty == watch.tried {
            watch.due = None;
            return None;
        }
        let due = watch.due.as_ref().and_then(|(seen, at)| {
            let same = *seen == dirty
                || (writing && seen.iter().map(|d| d.0).eq(dirty.iter().map(|d| d.0)));
            same.then_some(*at)
        });
        match due {
            Some(at) if now < at => Some(at),
            Some(_) => {
                let ids: Vec<DocumentId> = dirty.iter().map(|&(id, _)| id).collect();
                watch.due = None;
                watch.tried = dirty;
                self.auto_save(&ids);
                None
            }
            _ => {
                let at = now + AUTO_SAVE_DELAY;
                watch.due = Some((dirty, at));
                Some(at)
            }
        }
    }

    /// 开启「自动保存」时，在切换离开之前保存当前文档。
    pub(in crate::app) fn auto_save_active(&mut self) {
        if let Some(id) = self.editor.active().map(|d| d.id) {
            self.auto_save(&[id]);
        }
    }

    /// 开启「自动保存」时，保存 `ids` 中有修改的文档。
    ///
    /// 只保存有路径且可写的文档，跳过几种情况：不格式化，因为用户不在操作，不应产生额外改动；正在
    /// 格式化的文档，格式化结果返回时会修改内容；磁盘上已被其他程序修改的文档，避免未经提示覆盖；
    /// 窗口上有提示框时也不保存，提示框会使窗口失去焦点，用户随后点「不保存」就不再有效。保存成功
    /// 时不提示，失败时仍然提示。
    pub(in crate::app) fn auto_save(&mut self, ids: &[DocumentId]) {
        if self.effective_auto_save() == AutoSave::Off {
            return;
        }
        #[cfg(target_os = "macos")]
        if self
            .window
            .handle
            .as_deref()
            .is_some_and(crate::macos::has_sheet)
        {
            return;
        }
        for &id in ids {
            let Some(doc) = self.editor.document(id) else {
                continue;
            };
            let candidate =
                doc.is_dirty() && doc.title.is_none() && doc.unwritable_reason().is_none();
            // 文件已从磁盘上删除：不自动写回，改为提示一次重新创建的方法；文件恢复后被再次删除时
            // 重新提示。
            if candidate && doc.deleted_on_disk() {
                if self.deleted_told.insert(id) {
                    let name = doc.name().into_owned();
                    let message = match crate::keymap::shortcut(crate::keymap::Action::Save) {
                        Some(key) => t!("workspace-deleted-on-disk-key", name = name, key = key),
                        None => t!("workspace-deleted-on-disk", name = name),
                    };
                    self.notify(NoticeKind::Warning, message);
                }
                continue;
            }
            self.deleted_told.remove(&id);
            if candidate && doc.can_save_quietly() {
                self.write_document_with(id, None, true, true);
            }
        }
    }

    /// 返回是否保存成功：保存标签 `id`（给出 `to` 时另存为到该路径），并在状态栏提示结果。
    ///
    /// 另存为会产生新文件，文件树和 `⌘P` 的文件表随之更新。
    pub(in crate::app) fn save_document(&mut self, id: DocumentId, to: Option<PathBuf>) -> bool {
        self.write_document(id, to, false)
    }

    /// 返回是否保存成功；行为与 [`App::save_document`] 相同，但 `quiet` 为 `true` 时保存成功
    /// 不提示。
    pub(in crate::app) fn write_document(
        &mut self,
        id: DocumentId,
        to: Option<PathBuf>,
        quiet: bool,
    ) -> bool {
        self.write_document_with(id, to, quiet, false)
    }

    /// 返回是否保存成功；行为与 [`App::write_document`] 相同，但 `background` 为 `true` 时在后台
    /// 写出（见 `background_save.rs`），返回值表示是否已经开始写，保存结果在完成后再提示。
    ///
    /// 只有 `⌘S` 和自动保存使用后台写出：其他保存随后要关闭、提交，必须等写完。
    pub(in crate::app) fn write_document_with(
        &mut self,
        id: DocumentId,
        to: Option<PathBuf>,
        quiet: bool,
        background: bool,
    ) -> bool {
        // 后台还在存上一次：需要在后台再存的，等这次存完再存一次；需要马上存的，先等这次保存完成，
        // 两次写入不会先后颠倒。
        if self.saving(id) {
            if background && to.is_none() {
                self.disk.saves.queue(id, quiet);
                return true;
            }
            self.wait_for_save(id);
        }
        // 另存为到已在其他标签中打开的文件时，两个标签对应同一个文件，但内容各自独立，
        // 先保存哪一个都会覆盖另一个的内容。因此对方有未保存的修改时不保存；对方没有修改时
        // 关闭对方的标签，内容以本次保存的为准。
        let to = to.map(|path| plinth_editor::canonical_path(&path));
        let other = to.as_ref().and_then(|path| {
            self.editor
                .documents
                .iter()
                .find(|d| d.id != id && d.path.as_ref() == Some(path))
                .map(|d| (d.id, d.is_dirty()))
        });
        if let Some((_, true)) = other {
            let name = to
                .as_deref()
                .map(plinth_editor::display_name)
                .unwrap_or_default();
            self.notify(
                NoticeKind::Error,
                t!("workspace-save-as-dirty-elsewhere", name = name),
            );
            return false;
        }

        let Some(doc) = self.editor.document(id) else {
            return false;
        };
        let layout = self.editor.root().and_then(|root| {
            let path = to.as_deref().or(doc.path.as_deref())?;
            let layout = plinth_config::WorkspaceLayout::new(root);
            layout.normalize_relative(path)?;
            Some(layout)
        });
        let lock = match layout.as_ref().map(|layout| layout.try_acquire_lock()) {
            Some(Ok(Some(lock))) => Some(lock),
            Some(Ok(None)) => {
                self.notify(NoticeKind::Warning, t!("workspace-save-locked"));
                return false;
            }
            Some(Err(error)) => {
                let name = doc.name().into_owned();
                self.save_failed(id, &name, &error);
                return false;
            }
            None => None,
        };
        let Some(doc) = self.editor.document_mut(id) else {
            return false;
        };
        let saved_as = to.is_some();
        // 所有保存都经过这里：磁盘上的文件已被其他程序修改、用户还没选择保留哪一边时不写，
        // 切到该文档，由冲突卡片决定。关闭时选「保存」、保存时格式化期间才发现冲突，都在这里拦下。
        if !saved_as && doc.check_overwrite() {
            drop(lock);
            let name = doc.name().into_owned();
            if let Some(index) = self.editor.index_of(id) {
                self.show_document(index);
            }
            self.notify(
                NoticeKind::Error,
                t!("workspace-save-conflict", name = name),
            );
            return false;
        }
        let Some(doc) = self.editor.document_mut(id) else {
            return false;
        };
        doc.tidy_for_save_with_defaults(to.as_deref(), quiet, self.config.insert_final_newline);
        let Some(doc) = self.editor.document_mut(id) else {
            return false;
        };
        let edited = doc.is_dirty();
        if background && to.is_none() {
            match doc.begin_save() {
                Ok(Some(job)) => {
                    self.save_in_background(id, job, quiet, edited, lock);
                    return true;
                }
                Ok(None) => {}
                Err(e) => {
                    let name = doc.name().into_owned();
                    self.save_failed(id, &name, &e);
                    return false;
                }
            }
        }
        let result = match to {
            Some(path) => doc.save_as(path),
            None => doc.save(),
        };
        let name = doc.name().into_owned();

        match result {
            Ok(()) => {
                drop(lock);
                self.mark_document_saved(id);
                if !quiet && !self.writing_workspace() {
                    self.flash(t!("workspace-saved", name = name));
                }
                self.note_edit_saved(id, edited);
                if saved_as {
                    if let Some((other, _)) = other {
                        self.close_documents(&[other]);
                    }
                    let path = self.editor.document(id).and_then(|d| d.path.clone());
                    if let (Some(ws), Some(path)) = (&mut self.editor.workspace, &path) {
                        ws.refresh_paths(std::slice::from_ref(path));
                    }
                    self.picker_touched(path.into_iter().collect());
                }
                self.request_redraw();
                true
            }
            // 另存为的新位置不以管理员身份重试：那是用户刚选的地方，可以换一个。
            Err(e) if saved_as => {
                self.notify(
                    NoticeKind::Error,
                    t!("workspace-save-failed", name = name, error = e.to_string()),
                );
                false
            }
            Err(e) => {
                self.save_failed(id, &name, &e);
                false
            }
        }
    }

    /// 另存为沿用已有文件名，未命名的笔记默认按 `files.defaultFileName` 和 `files.defaultExtension` 生成建议文件名。
    pub(in crate::app) fn save_as_name(&self, id: DocumentId) -> String {
        let default_ext = self.default_file_extension().dot_ext();
        let naming = self.default_file_name();
        self.editor.document(id).map_or_else(
            || "untitled.txt".into(),
            |doc| {
                if doc.path.is_none()
                    && doc.preview_kind() == Some(plinth_editor::PreviewKind::Markdown)
                {
                    let stem = if naming == plinth_config::DefaultFileName::FirstHeading {
                        doc.text()
                            .rope()
                            .and_then(|r| naming::suggested_markdown_stem(&r.to_string()))
                            .unwrap_or_else(|| "untitled".to_owned())
                    } else {
                        "untitled".to_owned()
                    };
                    format!("{stem}{default_ext}")
                } else {
                    doc.name().into_owned()
                }
            },
        )
    }

    /// 窗口重新获得焦点时检查外部修改。
    ///
    /// 所有已打开的文档都与磁盘比对，因为不在已打开目录中的文件不受监视。目录处于监视状态时，
    /// 文件树和 `⌘P` 的文件表已经保持最新；没有监视（启动监视失败）时，重读文件树，并让
    /// `⌘P` 的文件表在下次使用时于后台重新遍历。
    pub(in crate::app) fn check_disk(&mut self) {
        self.sync_documents(|_| true);
        self.preview.markdown.images.evict_changed_local();
        let live = self
            .disk
            .watcher
            .as_ref()
            .is_some_and(plinth_editor::Watcher::reliable);

        if !live {
            if self.library_shown() {
                self.refresh_library();
            }
            self.invalidate_flat_notes();
            if let Some(ws) = self.editor.workspace.as_mut() {
                ws.refresh();
            }
            self.overlays.picker.stale = true;
        }

        self.relayout();
        self.clamp_scroll();
        self.request_redraw();
    }
}
