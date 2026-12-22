//! 新建笔记模板选择器：汇总内置常用模板、工作区自定义模板目录与已启用扩展模板。

use plinth_config::templates::{self, Source, Template};
use plinth_i18n::t;

use super::*;
use crate::app::input::palette::{matched, needle, rate};

/// 模板选择器中的单条模板记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TemplateEntry {
    /// See [`Template::id`].
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) source: String,
    /// Text of the new note, filled in for today.
    pub(crate) content: String,
}

impl TemplateEntry {
    fn new(template: &Template, date: &str) -> Self {
        Self {
            id: template.id.clone(),
            title: template.name.clone(),
            source: match &template.source {
                Source::Builtin => t!("tpl-source-builtin").to_owned(),
                Source::Library => t!("tpl-source-workspace").to_owned(),
                Source::Extension(id) => id.clone(),
            },
            content: template.text(date),
        }
    }
}

fn local_date_stamp() -> String {
    let (y, m, d, _, _, _) = crate::system::local_time();
    format!("{y:04}-{m:02}-{d:02}")
}

fn template_rank(needle: &[char], entry: &TemplateEntry) -> Option<u32> {
    [entry.title.as_str(), entry.source.as_str()]
        .into_iter()
        .filter_map(|text| rate(needle, text))
        .min()
}

impl App {
    /// Every template that a note can start from, those used last on this device first.
    pub(crate) fn templates(&self) -> Vec<TemplateEntry> {
        let mut all = templates::list(self.editor.root());
        if self.extensions_enabled() {
            all.extend((self.extensions.templates.iter()).map(|entry| {
                Template::from_extension(&entry.extension_id, &entry.title, &entry.content)
            }));
        }
        templates::recent_first(&mut all, &self.state.recent_templates);
        let date = local_date_stamp();
        all.iter()
            .map(|template| TemplateEntry::new(template, &date))
            .collect()
    }

    /// Remembers that the template `id` was used, so that it comes first the next time.
    pub(in crate::app) fn remember_template(&mut self, id: &str) {
        self.update_state(|state| templates::remember(&mut state.recent_templates, id));
    }

    /// Opens a new note made from `entry` and remembers that it was used.
    pub(in crate::app) fn new_file_from_entry(&mut self, entry: &TemplateEntry) {
        self.remember_template(&entry.id);
        self.new_file_from_template(&entry.content);
    }

    /// 打开「从模板新建…」选择器，按名称或来源搜索模板并创建未命名笔记。
    pub(in crate::app) fn open_template_picker(&mut self) {
        let entries = self.templates();
        self.finish_name_input();
        self.overlays.picker.places = None;
        self.overlays.picker.notebook = None;
        self.overlays.picker.property = None;
        self.overlays.picker.folders = false;
        self.overlays.picker.languages = false;
        self.overlays.picker.themes = false;
        self.overlays.picker.theme_rows.clear();
        self.overlays.picker.recent_only = false;
        self.overlays.picker.local_history = false;
        self.overlays.picker.history_entries.clear();
        self.overlays.picker.templates = true;
        self.overlays.picker.template_entries = entries;
        self.overlays.picker.open = true;
        self.overlays.picker.doc = self.editor.active().map(|d| d.id);
        self.overlays.picker.input.set_text("");
        self.focus = Focus::Picker;
        self.picker_refresh();
        self.relayout();
        self.reset_blink();
        self.request_redraw();
    }

    pub(in crate::app) fn template_picker_refresh(&mut self) {
        let needle = needle(self.overlays.picker.input.text());
        let entries = &self.overlays.picker.template_entries;
        if needle.is_empty() {
            self.overlays.picker.hits = (0..entries.len()).collect();
            return;
        }
        let mut ranked: Vec<(u32, usize)> = entries
            .iter()
            .enumerate()
            .filter_map(|(i, entry)| template_rank(&needle, entry).map(|rank| (rank, i)))
            .collect();
        ranked.sort();
        self.overlays.picker.hits = ranked.into_iter().map(|(_, i)| i).collect();
    }

    pub(crate) fn template_picker_matched(&self, row: usize) -> (Vec<usize>, Vec<usize>) {
        let needle = needle(self.overlays.picker.input.text());
        let Some(entry) = self
            .overlays
            .picker
            .hits
            .get(row)
            .and_then(|&i| self.overlays.picker.template_entries.get(i))
            .filter(|_| !needle.is_empty())
        else {
            return (Vec::new(), Vec::new());
        };
        let in_title = matched(&needle, &entry.title);
        if in_title.is_empty() {
            (Vec::new(), matched(&needle, &entry.source))
        } else {
            (in_title, Vec::new())
        }
    }

    pub(in crate::app) fn template_picker_accept(&mut self) {
        let Some(&idx) = self.overlays.picker.hits.get(self.overlays.picker.selected) else {
            return;
        };
        let Some(entry) = self.overlays.picker.template_entries.get(idx).cloned() else {
            return;
        };
        self.close_picker();
        self.new_file_from_entry(&entry);
    }

    /// 在系统文件管理器中打开当前工作区自定义模板目录（优先沿用 `.templates`，否则自动创建 `templates`）。
    #[cfg(not(target_arch = "wasm32"))]
    pub(in crate::app) fn open_templates_dir(&mut self) {
        let Some(root) = self.editor.root() else {
            return;
        };
        let dir = templates::folder(root);
        if let Err(error) = plinth_backend::fs::create_dir_all(&dir) {
            self.flash(t!("settings-link-open-failed", error = error.to_string()));
            return;
        }
        if cfg!(test) {
            return;
        }
        if let Err(error) = crate::system::open_with_default_app(&dir) {
            self.flash(t!("settings-link-open-failed", error = error.to_string()));
        }
    }
}
