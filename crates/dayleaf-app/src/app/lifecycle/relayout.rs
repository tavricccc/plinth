//! 窗口内各区域的布局编排：顶栏按钮、分栏预览、缩略图以及右上角浮层区域。

use super::*;

impl App {
    /// 重新计算各区域的矩形。
    ///
    /// 窗口尺寸、面板宽度、文档或预览状态变化后调用；面板跟着焦点关闭也在这一步完成。
    pub(crate) fn relayout(&mut self) {
        if self.settings.standalone {
            if let Some(renderer) = &self.frame.renderer {
                let (w, h) = renderer.logical_size();
                let window = Rect::new(0.0, 0.0, w, h);
                if window != self.layout.window {
                    self.layout = Layout {
                        window,
                        editor: window,
                        ..Layout::default()
                    };
                    self.settings.scroll = self
                        .settings
                        .scroll
                        .clamp(0.0, self.settings_scroll_area().1);
                }
            }
            return;
        }
        // 面板打开以后换了文档（Ctrl+W、切换文档、后退前进、新建文件）：面板里的符号、书签、用法
        // 都属于原来的文档，回车会在新文档里跳到错误的位置，所以关掉。`close_picker` 会再次
        // 调用本函数，那时面板已经关了。
        if self.overlays.picker.open
            && self.editor.active().map(|d| d.id) != self.overlays.picker.doc
        {
            self.close_picker();
            return;
        }
        // 浮层和焦点不分家：快捷键、点击把焦点挪到了其他位置（Ctrl+F、Ctrl+Shift+F、Ctrl+Tab、点编辑区……）
        // 时面板、输入条跟着关掉。否则 Esc 和回车都到不了面板，面板会一直留在屏幕上。
        if self.overlays.picker.open && self.focus != Focus::Picker {
            self.close_picker();
            return;
        }
        if self.bars.goto_input.is_some() && self.focus != Focus::Prompt {
            self.bars.goto_input = None;
        }
        // 切换到不能替换的文档时收起替换。
        if self.bars.find.replace_open && !self.can_replace() {
            self.bars.find.replace_open = false;
            if self.focus == Focus::Replace {
                self.focus = Focus::Search;
            }
        }
        let Some(renderer) = &self.frame.renderer else {
            return;
        };
        let (w, h) = renderer.logical_size();
        let prev_w = self.layout.window.w;
        self.sync_sidebar_for_width(prev_w, w);
        if self.panels.sidebar.peek
            && (self.panels.sidebar.visible
                || self.settings.open
                || self.overlays.picker.open
                || self.window.standalone_doc
                || self.is_start_home())
        {
            self.panels.sidebar.peek = false;
        }

        // 仅在「底部通栏」模式下占固定底栏高度；「悬浮胶囊」与「隐藏」均不压缩正文底边。
        let status_height = if self.status_bar_mode() == dayleaf_config::StatusBarMode::Bar {
            STATUS_HEIGHT
        } else {
            0.0
        };
        let rows = match (
            self.bars.find.open && self.editor.active.is_some(),
            self.bars.find.replace_open,
        ) {
            (false, _) => 0,
            (true, false) => 1,
            (true, true) => 2,
        };
        // Ctrl+P 面板高度随结果数变化：至少一行（显示「正在整理文件…」「没有匹配」），最多
        // `PICKER_MAX_ROWS` 行，且不能延伸到状态栏。
        let picker_rows = if self.overlays.picker.open {
            let room =
                (h - status_height - TOP_BAR_END - BAR_HEIGHT - 2.0 * PICKER_PAD - 16.0).max(0.0);
            let most = ((room / PICKER_ROW).floor() as usize).clamp(1, PICKER_MAX_ROWS);
            self.overlays.picker.hits.len().clamp(1, most)
        } else {
            0
        };
        let (panel, shown) = (self.panels.sidebar.width, self.sidebar_shown());
        self.layout = Layout::compute(
            w,
            h,
            panel,
            shown,
            rows,
            picker_rows,
            self.gutter_width(),
            status_height,
        );
        self.place_app_menu_button();
        if self.writing_workspace() {
            let show_app_menu = self.window.app_menu && self.app_menu_button_shown();
            let fixed_x = if show_app_menu {
                self.layout.app_menu_button.right() + BUTTON_GAP
            } else {
                8.0
            };
            // The hot zone depends on the switch's position: set it before asking for the share.
            self.layout.sidebar_button.x = fixed_x;
            let auto_hide = self.closed_header_tools_auto_hide();
            let share = self.closed_header_tools_share();
            let l = &mut self.layout;
            // In line with the search field while the column is open.
            let lower = CARD_MARGIN * 0.5 * shown.clamp(0.0, 1.0);
            l.sidebar_button.y = ISLAND_MARGIN + (TOP_BAR - BUTTON) / 2.0 + lower;
            // 侧栏开关永久固定在左上角，无论是展开、收起还是悬停预览都不横向跳动；
            // 单文档收起侧栏时随悬停显隐从 `0..SIDEBAR_TRIGGER_W` 平滑展开。
            l.sidebar_button.w = SIDEBAR_TRIGGER_W * share;
            let gap = SIDEBAR_TRIGGER_GAP * share;
            let right = l.head.right();
            l.head.x = if auto_hide {
                fixed_x + l.sidebar_button.w + gap
            } else {
                (l.top_bar.x + 8.0).max(l.sidebar_button.right() + gap)
            };
            l.head.w = (right - l.head.x).max(0.0);
        }
        self.place_writing_card(shown);
        // 差异：查找条放在差异的标题栏下面，不盖住标题栏右端的按钮。
        if self.layout.search.h > 0.0 && self.editor.active().is_some_and(|d| d.diff.is_some()) {
            self.layout.search.y += crate::app::diff::DIFF_HEADER;
        }

        self.place_window_controls();
        self.place_panes();
        self.place_editor_parts();
        // 依附于触发位置的浮层在窗格都排好以后再放。
        self.place_places();
        self.place_property_picker();
        if self.product_search_dialog() {
            let width = (w - 48.0).clamp(280.0, 640.0).min(w);
            let room = (h - 96.0).clamp(220.0, 468.0).min(h);
            // Whole rows only, so that the last one is not cut through.
            let filters = self.product_search_shows_filters();
            let list = crate::layout::PickerParts::search_dialog(
                Rect::new(0.0, 0.0, width, room),
                filters,
            )
            .list;
            let height = room - list.h % crate::layout::SEARCH_DIALOG_ROW_H;
            self.layout.picker = Rect::new(
                ((w - width) * 0.5).round(),
                ((h - height) * 0.36).max(36.0).round(),
                width,
                height,
            );
        }
        self.animate_picker((w, h));
        if let Some(bottom) = self.overlays.picker.places_bottom {
            self.layout.picker.y = bottom - self.layout.picker.h;
        }

        if !self.panels.sidebar.visible
            && self.panels.sidebar.peek
            && self.panels.sidebar.motion.is_none()
        {
            if self.writing_workspace() {
                let sheet_x = CARD_MARGIN;
                let sheet_top = self.layout.top_bar.bottom().max(TOP_BAR_END) + 4.0;
                let sheet_bottom = (h - 12.0).max(sheet_top + 120.0).min(h - 4.0);
                let sheet_w = self.layout.sidebar.w.min((w - sheet_x * 2.0).max(160.0));
                let sheet_h = (sheet_bottom - sheet_top).max(0.0);
                self.layout.sidebar = Rect::new(sheet_x, sheet_top, sheet_w, sheet_h);
                self.layout.sidebar_header = Rect::new(sheet_x, sheet_top, sheet_w, SIDEBAR_HEADER);
                self.layout.tree = Rect::new(
                    sheet_x,
                    self.layout.sidebar_header.bottom(),
                    sheet_w,
                    (self.layout.sidebar.bottom() - self.layout.sidebar_header.bottom()).max(0.0),
                );
            } else {
                self.layout.sidebar.x = 0.0;
                self.layout.sidebar_header.x = 0.0;
                self.layout.tree.x = 0.0;
            }
        }

        self.place_notebook_search((w, h));
        self.place_notebook_sidebar();
        self.clamp_flat_scroll();
        self.sync_library();
        // 搜索有自己的列表，不能命中工作区文件树原来的区域。
        if self.panels.sidebar.view == SidebarView::Search {
            let tree = self.layout.tree;
            self.layout.tree = Rect::new(tree.x, tree.y, 0.0, 0.0);
        }
        self.sync_wrap();
    }

    /// 在编辑区里放置随当前文档变化的部分：右上角文档操作、大纲、分栏预览、
    /// 合并的两侧、缩略图。
    pub(in crate::app) fn place_editor_parts(&mut self) {
        self.place_doc_actions();
        self.place_outline();
        self.place_day();
        self.place_preview_button();
        self.place_browser_button();
        self.place_split();
        self.place_minimap();
        self.place_message();
    }

    /// An open day has its week above the text, and its tasks and thoughts beside it, or below it
    /// when there is no room for both.
    fn place_day(&mut self) {
        use crate::view::writing::page::header_height;
        /// Narrowest page that shows the diary and the panel side by side.
        const SIDE_BY_SIDE: f32 = 640.0;
        const MARGIN: f32 = 14.0;
        self.layout.day_header = Rect::default();
        self.layout.day_panel = Rect::default();
        let l = &self.layout;
        if self.library_shown()
            || self.area_page_shown()
            || crate::app::workspace::writing::active_diary_day(self).is_none()
            || l.editor.h < 320.0
            || l.editor.w < 260.0
        {
            return;
        }
        let l = &mut self.layout;
        let page = l.editor;
        let header = header_height(page.w);
        l.day_header = Rect::new(page.x, page.y, page.w, header);
        let body = Rect::new(page.x, page.y + header, page.w, page.h - header);
        let (diary, panel) = if page.w >= SIDE_BY_SIDE {
            let w = (page.w * 0.4).clamp(300.0, 460.0).floor();
            let x = page.right() - MARGIN - w;
            (
                Rect::new(body.x, body.y, x - body.x, body.h),
                Rect::new(x, body.y, w, body.h - MARGIN),
            )
        } else {
            let h = (body.h * 0.5).max(190.0).min(body.h - 100.0).floor();
            let y = body.bottom() - h;
            (
                Rect::new(body.x, body.y, body.w, body.h - h - 8.0),
                Rect::new(body.x + 10.0, y, body.w - 20.0, h - 10.0),
            )
        };
        l.day_panel = panel;
        for rect in [&mut l.editor, &mut l.gutter, &mut l.text] {
            rect.y = diary.y;
            rect.h = diary.h;
        }
        l.text.w = (l.text.w - (page.w - diary.w)).max(0.0);
        l.editor.w = diary.w;
        if l.search.h > 0.0 {
            l.search.x = (diary.right() - SCROLLBAR_HIT - 8.0 - l.search.w).max(diary.x);
            l.search.y = diary.y + 8.0;
        }
    }

    /// Typst 有提示时，在文字（或只看预览时的页面）下方留出一行。
    fn place_message(&mut self) {
        // 一行界面小字加上下留白（逻辑像素）。
        const HEIGHT: f32 = 28.0;
        let present = self.typst_message().is_some();
        let l = &mut self.layout;
        l.message = Rect::default();
        if !present || l.editor.h < HEIGHT * 4.0 {
            return;
        }
        for rect in [&mut l.editor, &mut l.gutter, &mut l.text, &mut l.minimap] {
            rect.h = (rect.h - HEIGHT).max(0.0);
        }
        l.message = Rect::new(l.editor.x, l.editor.bottom(), l.editor.w, HEIGHT);
    }

    /// 写作工作区把编辑区收成浮起的圆角卡片：右、下留出窗口底色，笔记名称和按钮在卡片
    /// 第一行，拆分后的各窗格都在卡片里；侧栏收起时随侧栏平滑贴满窗口。
    fn place_writing_card(&mut self, shown: f32) {
        self.layout.card = Rect::default();
        self.layout.card_radius = dayleaf_render::Corners::default();
        if !self.writing_workspace() || self.window.standalone_doc {
            return;
        }
        let search_dialog = self.product_search_dialog();
        // A narrow window has the four places in tabs below the sheet.
        let tabs_h =
            if self.layout.window.w < SIDEBAR_AUTO_HIDE_WIDTH && self.library_root().is_some() {
                crate::view::writing::page::TABS_H
            } else {
                0.0
            };
        let l = &mut self.layout;
        let w = l.window;
        l.tabs = Rect::new(w.x, w.bottom() - tabs_h, w.w, tabs_h);
        let s = shown.clamp(0.0, 1.0);
        let m = (CARD_MARGIN * s).round();
        let x = l.top_bar.x;
        let right = l.window.right() - m;
        let card_bottom = l.window.bottom() - m.max(tabs_h);
        let editor_bottom = card_bottom - l.status.h;
        if right - x < 120.0 || editor_bottom < TOP_BAR_END + 80.0 {
            return;
        }
        let w = right - x;
        let top_bar = Rect::new(x, m, w, TOP_BAR);
        let card = Rect::new(x, m, w, (card_bottom - m).max(0.0));
        let editor = Rect::new(
            x,
            top_bar.bottom(),
            w,
            (editor_bottom - top_bar.bottom()).max(0.0),
        );
        if l.status.h > 0.0 {
            l.status = Rect::new(x, editor_bottom, w, l.status.h);
        }
        let gutter_w = l.gutter.w;
        l.card = card;
        l.card_radius = RADIUS_ISLAND * s;
        l.top_bar = top_bar;
        l.editor = editor;
        l.gutter = Rect::new(editor.x, editor.y, gutter_w, editor.h);
        l.text = Rect::new(
            editor.x + gutter_w,
            editor.y,
            (editor.w - gutter_w).max(0.0),
            editor.h,
        );
        if l.search.h > 0.0 {
            l.search.x = editor.right() - SCROLLBAR_HIT - 8.0 - l.search.w;
            l.search.y = editor.y + 8.0;
        }
        if l.picker.h > 0.0 && !search_dialog {
            l.picker.y = editor.y + 8.0;
        }
        let auto_hide = self.closed_header_tools_auto_hide();
        let share = self.closed_header_tools_share();
        let mut head_x = if auto_hide {
            self.layout.sidebar_button.x
        } else {
            top_bar.x + 8.0
        };
        let gap = SIDEBAR_TRIGGER_GAP * share;
        if top_bar.y < TOP_BAR_END && self.layout.sidebar_button.x < top_bar.right() {
            head_x = head_x.max(self.layout.sidebar_button.right() + gap);
        }
        self.layout.head = Rect::new(
            head_x,
            top_bar.y,
            (top_bar.right() - 8.0 - head_x).max(0.0),
            top_bar.h,
        );
    }

    /// 在顶栏左上角放置主菜单按钮（`☰`），并将侧栏开关和顶栏内容让到其右侧。
    fn place_app_menu_button(&mut self) {
        let show = self.window.app_menu && self.app_menu_button_shown();
        let show_sidebar = self.sidebar_button_shown();
        let l = &mut self.layout;
        l.app_menu_button = Rect::default();
        if !show {
            return;
        }
        let y = ISLAND_MARGIN + (TOP_BAR - BUTTON) / 2.0;
        l.app_menu_button = Rect::new(8.0, y, BUTTON, BUTTON);
        let left_clear = if show_sidebar {
            l.sidebar_button.x = l.app_menu_button.right() + BUTTON_GAP;
            l.sidebar_button.right() + HEAD_GAP
        } else {
            l.app_menu_button.right() + HEAD_GAP
        };
        let right = l.head.right();
        l.head.x = (l.top_bar.x + HEAD_INSET).max(left_clear);
        l.head.w = (right - l.head.x).max(0.0);
    }

    /// 写作工作区打开文档时，在顶栏右端放置文档操作按钮（`⋯`），顶栏内容让出这一块。
    fn place_doc_actions(&mut self) {
        use crate::app::workspace::doc_chrome::{DOC_ACTIONS_H, DOC_ACTIONS_W};

        let show_doc = self.writing_workspace()
            && !self.settings.standalone
            && !self.library_shown()
            && !self.area_page_shown()
            && self
                .editor
                .active()
                .is_some_and(|d| d.reading.is_none() && d.diff.is_none());
        let l = &mut self.layout;
        l.doc_actions = Rect::default();
        if !show_doc {
            return;
        }
        let right = if l.controls.w > 0.0 && l.controls.x < l.top_bar.right() {
            l.controls.x - BUTTON_GAP
        } else {
            l.top_bar.right() - 8.0
        };
        if right - l.head.x >= DOC_ACTIONS_W + BUTTON {
            let x = right - DOC_ACTIONS_W;
            let y = l.top_bar.y + (l.top_bar.h - DOC_ACTIONS_H) / 2.0;
            l.doc_actions = Rect::new(x, y, DOC_ACTIONS_W, DOC_ACTIONS_H);
            if l.head.right() > x - BUTTON_GAP {
                l.head.w = (x - BUTTON_GAP - l.head.x).max(0.0);
            }
        }
    }

    /// 当前文件能切换预览时，在顶栏右端留出「源代码 / 分栏 / 预览」三个按钮，顶栏内容
    /// 让出这一块。
    ///
    /// 在可预览与不可预览的文件之间切换时，按钮组按比例从右侧展开或收起，顶栏内容随之让出或
    /// 收回空间。
    fn place_preview_button(&mut self) {
        let present = self.preview_switch_available();
        let share = self.motion.module_fx.preview.share(present);
        let l = &mut self.layout;
        l.preview = Rect::default();
        let full = crate::layout::PREVIEW_GROUP_W;
        if share <= 0.0 || l.head.w < full * 2.0 {
            return;
        }
        let (head, w) = (l.head, full * share);
        l.preview = Rect::new(
            head.right() - w,
            head.y + (head.h - SEGMENT_HEIGHT) / 2.0,
            w,
            SEGMENT_HEIGHT,
        );
        l.head.w -= (full + HEAD_GAP) * share;
    }

    /// 当前文件是网页（`App::browser_page`）时，在顶栏右端留出「在浏览器中打开」按钮，顶栏内容
    /// 让出该处；出现、消失的动画同预览切换。
    fn place_browser_button(&mut self) {
        let share = self
            .motion
            .module_fx
            .browser
            .share(self.browser_page().is_some());
        let l = &mut self.layout;
        l.browser = Rect::default();
        if share <= 0.0 || l.head.w < BUTTON * 4.0 {
            return;
        }
        let (head, w) = (l.head, BUTTON * share);
        l.browser = Rect::new(
            head.right() - w,
            head.y + (head.h - BUTTON) / 2.0,
            w,
            BUTTON,
        );
        l.head.w -= (BUTTON + HEAD_GAP) * share;
    }

    /// 分栏预览中间的分隔线是否正被悬停或拖动。
    pub(crate) fn split_divider_active(&self) -> bool {
        self.pointer.hover == Hover::SplitDivider
            || matches!(self.pointer.drag, Drag::SplitDivider { .. })
    }

    /// 分栏预览：编辑区左右分开，左边是行号栏和文字，右边画预览，中间一道分隔线。
    ///
    /// 左边占的比例按 `split_share`（默认各占一半），两边都至少留 `SPLIT_MIN`；编辑区太窄、
    /// 两边都放不下 `SPLIT_MIN` 时不分，只显示源代码。
    fn place_minimap(&mut self) {
        // 编辑区窄于该宽度时不显示（逻辑像素，经验值）：优先留给代码。
        const MINIMAP_MIN: f32 = 480.0;
        // 缩略图占的宽度（逻辑像素，经验值），右边一段让给滚动条。
        const MINIMAP_W: f32 = 84.0;
        self.layout.minimap = Rect::default();
        let shows_code = self.editor.active().is_some_and(|doc| {
            doc.shows_text()
                && doc.diff.is_none()
                && doc.preview_mode() != dayleaf_editor::PreviewMode::Preview
        });
        let l = &mut self.layout;
        if self.config.minimap != Some(true) || !shows_code || l.editor.w < MINIMAP_MIN {
            return;
        }
        l.text.w = (l.text.w - MINIMAP_W).max(0.0);
        l.minimap = Rect::new(
            l.text.right(),
            l.editor.y,
            MINIMAP_W - SCROLLBAR_HIT,
            l.editor.h,
        );
    }

    fn place_split(&mut self) {
        // 分栏时每一半的最小宽度（逻辑像素，经验值）。
        const SPLIT_MIN: f32 = 240.0;
        // 分隔线两侧各放宽的可拖动范围（逻辑像素，经验值）。
        const GRIP: f32 = 4.0;
        let share = self.preview.split_share.unwrap_or(0.5);
        let l = &mut self.layout;
        l.split = Rect::default();
        l.split_divider = Rect::default();
        let split = self.editor.active().map(|d| d.preview_mode());
        if split != Some(dayleaf_editor::PreviewMode::Split) || l.editor.w < SPLIT_MIN * 2.0 {
            return;
        }
        let left = (l.editor.w * share)
            .round()
            .clamp(SPLIT_MIN, l.editor.w - SPLIT_MIN);
        l.split_divider = Rect::new(
            l.editor.x + left - GRIP,
            l.editor.y,
            2.0 * GRIP + 1.0,
            l.editor.h,
        );
        let shrink = l.editor.w - left;
        l.split = Rect::new(
            l.editor.x + left + 1.0,
            l.editor.y,
            shrink - 1.0,
            l.editor.h,
        );
        l.editor.w = left;
        l.text.w = (l.text.w - shrink).max(0.0);
        // 查找条贴着编辑区右边。
        l.search.x -= shrink;
    }

    /// 右上角的提示、冲突卡片和输入条所在的区域。
    pub(crate) fn overlay_area(&self) -> Rect {
        if self.settings.standalone {
            return self.layout.window;
        }
        if self.settings.open {
            return self.settings_layout().card;
        }
        self.layout.editor
    }

    /// 右上角浮层的上边界（不含留白）：查找条打开时是查找条的下边。
    pub(crate) fn overlay_top(&self) -> f32 {
        if self.settings.standalone {
            return self.layout.window.y;
        }
        if self.settings.open {
            return self.settings_layout().header.bottom();
        }
        if self.layout.search.h > 0.0 {
            self.layout.search.bottom()
        } else {
            self.layout.editor.y
        }
    }
}
