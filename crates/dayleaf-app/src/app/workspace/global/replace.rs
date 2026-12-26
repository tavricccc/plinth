//! 全局搜索面板的跨文件与单文件替换。

use super::*;
use crate::app::workspace::local_history;

/// 弹出确认框时用户看到的替换范围。确认时与当时的状态不同，就不替换。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacePlan {
    /// 结果列表的版本：重新搜索、移除结果都会使它变化。
    version: u64,
    query: Query,
    replacement: String,
    folders: Vec<PathBuf>,
    /// 其中已打开的文件，以及文档当时的修订号。
    opened: Vec<(dayleaf_editor::DocumentId, u64)>,
}

/// 替换没有打开的文件，写回之前先在版本历史中保留原来的内容。
fn replace_closed(
    history: Option<&Path>,
    path: &Path,
    query: &Query,
    replacement: &str,
    matches: &[LineMatch],
) -> Result<usize, String> {
    replace_in_file(path, query, replacement, matches, |before| {
        let kept = history
            .is_some_and(|root| local_history::keep_snapshot(root, path, &before.to_string()));
        if kept {
            Ok(())
        } else {
            Err(t!("workspace-replace-no-version").to_owned())
        }
    })
}

/// 跨文件替换的统计。
#[derive(Debug, Default)]
pub(super) struct ReplaceTally {
    /// 有替换的文件数。
    files: usize,
    /// 替换的总处数。
    count: usize,
    /// 有替换且已打开的文件数：替换在文档中进行，尚未保存。
    opened: usize,
    /// 替换失败的文件，每项是文件名和原因（显示给用户的文字）。
    failed: Vec<String>,
}

impl ReplaceTally {
    /// 记录文件 `path` 的替换结果：成功时为替换的处数，失败时为原因；`open` 表示文件已打开。
    pub(super) fn add(&mut self, path: &Path, result: Result<usize, String>, open: bool) {
        match result {
            Ok(n) => {
                self.files += usize::from(n > 0);
                self.count += n;
                self.opened += usize::from(open && n > 0);
            }
            Err(e) => {
                let name = dayleaf_editor::display_name(path);
                let message = t!("workspace-replace-failed-file", name = name, error = e);
                self.failed.push(message);
            }
        }
    }
}

impl App {
    /// 结果列表是否对应当前的查询条件和工作区，且每个文件都能替换。
    fn replaceable(&self) -> bool {
        let g = &self.panels.global;
        !self.global_stale()
            && !g.engine.is_running()
            && g.replacing.is_none()
            && self
                .editor
                .workspace
                .as_ref()
                .is_some_and(|ws| ws.folders().eq(g.engine.searched_folders()))
            && g.engine
                .results
                .iter()
                .all(|file| file.open_document.is_none())
    }

    /// 返回当前结果的替换范围；结果不全或已过时时返回 `None`。
    fn replacement_plan(&self) -> Option<ReplacePlan> {
        let engine = &self.panels.global.engine;
        if !self.replaceable()
            || engine.total() == 0
            || engine.is_truncated()
            || engine.gave_up()
            || engine.incomplete()
        {
            return None;
        }
        let found: HashSet<&Path> = engine.results.iter().map(|f| f.path.as_path()).collect();
        Some(ReplacePlan {
            version: engine.version(),
            query: engine.query()?.clone(),
            replacement: self.panels.global.replace.text().to_owned(),
            folders: engine.searched_folders().map(Path::to_path_buf).collect(),
            opened: (self.editor.documents.iter())
                .filter(|d| d.path.as_deref().is_some_and(|path| found.contains(path)))
                .map(|d| (d.id, d.revision))
                .collect(),
        })
    }

    /// 弹出确认框，用户确认后执行全部替换。
    ///
    /// 未打开的文件会直接写回磁盘，因此须先确认；确认后经事件循环进入
    /// [`App::replace_all_confirmed`]。搜索未完成、结果被截断或不全、没有结果时不弹出确认框，
    /// 改为在状态栏提示原因。
    pub(in crate::app) fn ask_replace_all(&mut self) {
        if self.editor.workspace.is_none() {
            return;
        }
        let g = &self.panels.global;

        if g.replacing.is_some() || !g.row_replacing.is_empty() {
            self.flash(t!("workspace-replace-all-busy"));
        } else if g.due.is_some() || g.engine.is_running() {
            self.flash(t!("workspace-replace-all-searching"));
        } else if g.engine.is_truncated() {
            self.flash(t!(
                "workspace-replace-all-too-many",
                max = dayleaf_editor::MAX_RESULTS
            ));
        } else if g.engine.incomplete() {
            self.flash(t!("workspace-search-incomplete"));
        } else if g.engine.gave_up() {
            self.flash(t!("editor-replace-all-gave-up"));
        } else if g.engine.total() == 0 {
            self.flash(t!("workspace-replace-all-nothing"));
        } else if let Some(plan) = self.replacement_plan() {
            self.confirm_replace_all(plan);
        } else {
            self.flash(t!("workspace-replace-all-changed"));
        }

        self.request_redraw();
    }

    /// 弹出全部替换的确认框。
    ///
    /// 主文本写明文件数、匹配数和替换文字，说明文本提示原来的内容保留在版本历史中。
    /// 「替换」为默认按钮（`↩`），「取消」对应 `Esc`。
    fn confirm_replace_all(&mut self, plan: ReplacePlan) {
        use crate::app::AlertButton;
        let total = self.panels.global.engine.total();
        let files = self.panels.global.engine.results.len();
        let message = if plan.replacement.is_empty() {
            t!(
                "workspace-replace-all-confirm-delete",
                files = files,
                total = total
            )
        } else {
            // 替换文字完整显示、不截短，便于用户核对；过长时提示框自动折行。
            t!(
                "workspace-replace-all-confirm",
                files = files,
                total = total,
                replacement = plan.replacement.as_str()
            )
        };
        let buttons = vec![
            AlertButton::new(t!("workspace-replace-all-button")),
            AlertButton::cancel(t!("common-cancel")),
        ];
        let warning = t!("workspace-replace-all-warning");
        self.show_alert(&message, warning, buttons, None, move |index, _| {
            (index == 0).then(|| UserEvent::ReplaceAllConfirmed(Box::new(plan.clone())))
        });
    }

    /// 处理确认框上的全部替换确认。
    ///
    /// 仅当结果、替换文字、工作区和已打开的文档都与弹出确认框时相同才替换；
    /// 否则在状态栏说明原因，不替换用户未确认的结果。
    pub(in crate::app) fn replace_all_confirmed(&mut self, plan: &ReplacePlan) {
        if self.replacement_plan().as_ref() != Some(plan) {
            self.flash(t!("workspace-replace-all-changed"));
            return;
        }
        self.replace_all_global(plan);
    }

    /// 替换结果列表中剩余的全部匹配，在状态栏提示结果，之后重新搜索。
    ///
    /// 已打开的文件在文档中替换，在界面线程完成；没有打开的文件需要逐个读取、写回磁盘，文件数可达
    /// 数千个，在后台完成，结束后由 [`App::poll_replace_all`] 提示结果。
    fn replace_all_global(&mut self, plan: &ReplacePlan) {
        let (query, replacement) = (plan.query.clone(), plan.replacement.clone());
        // 只替换结果列表中剩余的匹配；用户已从结果中移除的不替换。结果替换完就作废（最后重新
        // 搜索），直接取走，不复制；引擎随即清空，结果行跟着重排，即使之后没能重新搜索也不会
        // 指向已取走的结果。
        let expected = self.panels.global.engine.total();
        let files_left = std::mem::take(&mut self.panels.global.engine.results);
        self.panels.global.engine.clear();
        self.panels.global.rebuild_rows();
        self.panels.global.replace.remember();

        let mut tally = ReplaceTally::default();
        let mut closed = Vec::new();
        for file in files_left {
            match self.document_at(&file.path) {
                Some(doc) => {
                    let result = replace_in_document(doc, &query, &replacement, &file.matches)
                        .map_err(str::to_owned);
                    tally.add(&file.path, result, true);
                }
                None => closed.push(file),
            }
        }
        if closed.is_empty() {
            self.finish_replace_all(tally, expected);
            return;
        }

        let history = self.local_history_root();
        let (sender, receiver) = mpsc::channel();
        self.panels.global.replacing = Some((receiver, expected));
        self.spawn_then(UserEvent::Replaced, move || {
            for file in &closed {
                let result = replace_closed(
                    history.as_deref(),
                    &file.path,
                    &query,
                    &replacement,
                    &file.matches,
                );
                tally.add(&file.path, result, false);
            }
            let _ = sender.send(tally);
        });
    }

    /// 收取后台完成的替换，提示结果：单个文件的替换（[`App::replace_row`]）和跨文件替换。
    pub(in crate::app) fn poll_replace_all(&mut self) {
        let mut rows = Vec::new();
        self.panels
            .global
            .row_replacing
            .retain(|receiver| match receiver.try_recv() {
                Ok(done) => {
                    rows.push(done);
                    false
                }
                Err(mpsc::TryRecvError::Empty) => true,
                Err(mpsc::TryRecvError::Disconnected) => false,
            });
        for (path, result) in rows {
            self.row_replaced(path, result);
        }

        let Some((receiver, expected)) = &self.panels.global.replacing else {
            return;
        };
        let Ok(tally) = receiver.try_recv() else {
            return;
        };
        let expected = *expected;
        self.panels.global.replacing = None;
        self.finish_replace_all(tally, expected);
    }

    /// 在状态栏提示跨文件替换的结果 `tally`，之后重新搜索；`expected` 是替换前结果列表中的总处数。
    fn finish_replace_all(&mut self, tally: ReplaceTally, expected: usize) {
        let ReplaceTally {
            files,
            count,
            opened,
            failed,
        } = tally;
        let mut message = t!("workspace-replace-all-done", files = files, count = count);

        if opened > 0 {
            message.push_str(&t!("workspace-replace-all-unsaved", opened = opened));
        }

        let stale = expected.saturating_sub(count);
        if failed.is_empty() && stale > 0 {
            message.push_str(&t!("workspace-replace-all-stale", stale = stale));
        }

        if let Some(first) = failed.first() {
            message.push_str(&t!(
                "workspace-replace-all-failed",
                count = failed.len(),
                error = first.as_str()
            ));
        }

        self.flash(message);
        self.run_global_search();
    }

    /// 返回路径为 `path` 的已打开文档；尚未读取的不算，它的内容以磁盘为准。
    fn document_at(&mut self, path: &Path) -> Option<&mut Document> {
        self.editor
            .documents
            .iter_mut()
            .find(|d| d.path.as_deref() == Some(path) && !d.is_pending())
    }

    /// 返回有未保存修改的文档的路径和当前内容（rope 共享持有，不复制），项目搜索据此按内存中的
    /// 内容搜索这些文件。
    ///
    /// 未命名的文档不在其中。
    pub(in crate::app) fn dirty_ropes(&self) -> Vec<(PathBuf, ropey::Rope)> {
        self.editor
            .documents
            .iter()
            .filter(|d| d.is_dirty())
            .filter_map(|d| Some((d.path.clone()?, d.text().rope()?.clone())))
            .collect()
    }

    /// 返回路径为 `path`、有未保存修改的文档的当前内容；没有这样的文档时返回 `None`。
    pub(super) fn dirty_rope(&self, path: &Path) -> Option<ropey::Rope> {
        self.editor
            .documents
            .iter()
            .find(|d| d.path.as_deref() == Some(path))
            .filter(|d| d.is_dirty())
            .and_then(|d| d.text().rope().cloned())
    }

    /// 替换第 `index` 个结果行：文件行替换该文件中剩余的全部匹配，匹配行只替换这一处。
    ///
    /// 已打开的文件在文档中替换。没有打开的文件需要读取、替换并写回磁盘（最大可达 4 GB），
    /// 在后台进行：这些匹配先从结果中移除，完成后由 [`App::row_replaced`] 提示结果，
    /// 并在后台重新搜索该文件。
    pub(super) fn replace_row(&mut self, index: usize) {
        if self.editor.workspace.is_none() {
            return;
        }
        if !self.replaceable() {
            self.flash(t!("workspace-replace-all-changed"));
            return;
        }
        let Some(&row) = self.panels.global.rows().get(index) else {
            return;
        };
        let Some(query) = self.panels.global.engine.query().cloned() else {
            return;
        };
        let file = &self.panels.global.engine.results[row.file()];
        let path = file.path.clone();
        let matches = match row {
            ResultRow::File(_) => file.matches.clone(),
            ResultRow::Match(_, m) => vec![file.matches[m].clone()],
            ResultRow::More(..) => return,
        };
        let replacement = self.panels.global.replace.text().to_owned();

        let Some(doc) = self.document_at(&path) else {
            match row {
                ResultRow::File(_) => self.panels.global.engine.remove_file(&path),
                ResultRow::Match(_, m) => self.panels.global.engine.remove_match(&path, m),
                ResultRow::More(..) => return,
            }
            self.after_results_changed(index);
            let history = self.local_history_root();
            let (sender, receiver) = mpsc::channel();
            self.panels.global.row_replacing.push(receiver);
            self.spawn_then(UserEvent::Replaced, move || {
                let result =
                    replace_closed(history.as_deref(), &path, &query, &replacement, &matches);
                let _ = sender.send((path, result));
            });
            return;
        };
        let result = replace_in_document(doc, &query, &replacement, &matches).map(|n| n > 0);

        match result {
            Ok(true) => {}
            Ok(false) => self.flash(t!("workspace-replace-stale")),
            Err(e) => self.notify(
                NoticeKind::Error,
                t!("workspace-replace-failed", error = e.to_string()),
            ),
        }

        // 只重新搜索这一个文件，避免结果列表被整个清空再重建。
        let rope = self.dirty_rope(&path);
        self.panels.global.engine.refresh_file(&path, rope.as_ref());
        self.after_results_changed(index);
    }

    /// 后台替换完没有打开的文件 `path`：替换失败或匹配已经过时时提示，之后在后台重新搜索该文件。
    fn row_replaced(&mut self, path: PathBuf, result: Result<usize, String>) {
        match result {
            Ok(0) => self.flash(t!("workspace-replace-stale")),
            Ok(_) => {}
            Err(e) => self.notify(NoticeKind::Error, t!("workspace-replace-failed", error = e)),
        }
        self.panels.global.engine.refresh_files([(path, None)]);
        self.request_redraw();
    }
}
