//! 采用配置文件中的新配置：按变化的项更新本窗口。

use super::*;

impl App {
    /// 改用配置文件中刚写好的配置 `config`，按变化的项更新本窗口。
    ///
    /// `config` 由另一个窗口写入，或者是本窗口写回时文件中带有手动修改的项。更新的内容包括字体和
    /// 字号、Tab 宽度、主题和各开关，效果与在本窗口的设置页中修改相同，只是不再写文件。
    pub(crate) fn adopt_config(&mut self, config: Config) {
        let old = std::mem::replace(&mut self.config, config);
        let new = &self.config;
        if old.shortcuts != new.shortcuts {
            self.reinstall_keymap();
        }
        let new = &self.config;
        let zoom = old.ui_zoom != new.ui_zoom;
        let fonts = old.editor_font != new.editor_font
            || old.ui_font != new.ui_font
            || old.ui_size != new.ui_size
            || old.markdown_body_font != new.markdown_body_font
            || old.markdown_note_font != new.markdown_note_font
            || old.markdown_heading_font != new.markdown_heading_font
            || old.editor_size != new.editor_size
            || old.markdown_custom_font_size != new.markdown_custom_font_size
            || old.markdown_font_size != new.markdown_font_size;
        let theme = (old.theme != new.theme || old.dark_theme != new.dark_theme)
            || old.light_theme != new.light_theme
            || old.ui_accent_color != new.ui_accent_color
            || old.ui_accent_hue != new.ui_accent_hue;
        let tab_width = (old.tab_width != new.tab_width)
            .then_some(new.tab_width)
            .flatten();
        let (wrap, sticky) = (
            old.word_wrap != new.word_wrap,
            old.sticky_scroll != new.sticky_scroll,
        );
        let images = old.markdown_remote_images != new.markdown_remote_images;
        let writing_focus = old.markdown_focus != new.markdown_focus;
        let hide_outline = old.outline != new.outline && new.outline == Some(false);
        let stop_preview_tabs =
            old.preview_on_click != new.preview_on_click && new.preview_on_click == Some(false);
        let compact = old.compact_folders != new.compact_folders;
        let file_excludes =
            old.files_exclude != new.files_exclude || old.files_visibility != new.files_visibility;
        let sort_order_changed = old.file_tree_sort_order != new.file_tree_sort_order;
        let word_unit_changed = old.ui_word_count_unit != new.ui_word_count_unit;
        let spell_changed = old.markdown_spell_check != new.markdown_spell_check
            || old.markdown_spell_check_dictionary != new.markdown_spell_check_dictionary;
        let front_matter_changed = old.markdown_front_matter_view != new.markdown_front_matter_view
            || old.markdown_hide_empty_front_matter != new.markdown_hide_empty_front_matter;
        let markdown_parse_changed = old.markdown_preserve_line_breaks
            != new.markdown_preserve_line_breaks
            || old.markdown_strict_mode != new.markdown_strict_mode
            || old.markdown_ext_highlight != new.markdown_ext_highlight
            || old.markdown_ext_super_sub != new.markdown_ext_super_sub
            || old.markdown_ext_wiki_links != new.markdown_ext_wiki_links
            || old.markdown_ext_footnotes != new.markdown_ext_footnotes
            || old.markdown_ext_callouts != new.markdown_ext_callouts
            || old.markdown_ext_comments != new.markdown_ext_comments
            || old.markdown_ext_emoji != new.markdown_ext_emoji
            || old.markdown_ext_autolink != new.markdown_ext_autolink
            || old.markdown_ext_toc != new.markdown_ext_toc
            || old.markdown_math_enabled != new.markdown_math_enabled
            || old.markdown_math_single_dollar != new.markdown_math_single_dollar
            || old.markdown_math_latex_delimiters != new.markdown_math_latex_delimiters;
        let default_eol_changed = old.default_line_ending != new.default_line_ending;
        let diff_layout = old.diff_inline != new.diff_inline;
        // 窗口字体同步。
        let language = old.language != new.language;
        if language {
            crate::set_locale(new.language.unwrap_or_default().resolve());
        }
        let title_bar = old.ui_native_title_bar != new.ui_native_title_bar;
        let attribution_enabled_changed = old.attribution_enabled != new.attribution_enabled;
        let experimental_agent_changed = old.experimental_agent != new.experimental_agent;
        let experimental_extensions_changed =
            old.experimental_extensions != new.experimental_extensions;

        if fonts || language {
            // 别的窗口已经用上了这些字体，这里也用得上；万一用不上，留着原来的字体。
            let _ = self.apply_fonts();
        }
        if zoom {
            self.apply_zoom();
        }
        if let Some(width) = tab_width {
            self.editor.tab_width = width;
            self.ensure_caret_visible();
        }
        if theme {
            self.apply_theme(self.config.theme.unwrap_or(ThemeChoice::Auto));
        }
        if sticky {
            self.caches.sticky_cache = None;
        }
        if wrap {
            self.word_wrap_changed();
        }
        if hide_outline {
            self.outline_disabled();
        }
        if stop_preview_tabs {
            self.preview_tab = None;
        }
        if compact {
            self.apply_compact_folders();
        }
        if default_eol_changed {
            self.editor.default_line_ending = self
                .config
                .default_line_ending
                .map(plinth_config::DefaultEol::to_line_ending);
        }
        if file_excludes {
            self.apply_file_filters();
        }
        if sort_order_changed {
            self.apply_file_tree_sort_order();
        }
        if word_unit_changed {
            self.status.words.done = None;
            self.status.words.read_done = None;
            self.track_words();
        }
        if spell_changed {
            self.preview.markdown.spell_cache.clear();
            self.preview.markdown.spell_deco_key = None;
        }
        if front_matter_changed {
            self.preview.markdown.property_layout_dirty = true;
        }
        if markdown_parse_changed {
            self.advance_markdown();
        }
        if diff_layout {
            self.apply_diff_layout();
        }
        plinth_editor::proxy::set_proxy_mode(plinth_editor::proxy::mode_from_config(
            self.config.system_proxy,
            self.config.network_proxy.as_deref(),
        ));
        self.sync_update_channel();
        if images {
            self.preview.markdown.forget_images();
        }
        if writing_focus {
            self.apply_markdown_focus(self.config.markdown_focus_mode().is_on());
        }
        if title_bar {
            self.sync_title_bar();
        }
        self.refresh_project_attribution();
        if !self.agent_enabled() {
            self.attribution.last_paste = None;
        }
        if experimental_extensions_changed {
            self.sync_extensions();
        }
        if (attribution_enabled_changed || experimental_agent_changed) && self.attribution_enabled()
        {
            let ids: Vec<DocumentId> = self.editor.documents.iter().map(|d| d.id).collect();
            for id in ids {
                self.load_document_attribution(id);
            }
        }
        self.relayout();
        self.request_redraw();
    }

    /// 设置何时显示空格和制表符。
    pub(in crate::app) fn set_render_whitespace(
        &mut self,
        choice: plinth_config::RenderWhitespace,
    ) {
        self.config.render_whitespace = Some(choice);
        self.save_config();
        self.request_redraw();
    }
}
