//! 窗口：状态、句柄、前后台、显示和隐藏。

use super::*;

/// 当文件名以 `.md` 或 `.markdown`（忽略大小写）结尾且前方仍有主体名称时去掉扩展名。
pub(crate) fn strip_markdown_ext(name: &str) -> &str {
    let bytes = name.as_bytes();
    for ext in [".markdown", ".md"] {
        if bytes.len() > ext.len()
            && bytes[bytes.len() - ext.len()..].eq_ignore_ascii_case(ext.as_bytes())
        {
            return &name[..bytes.len() - ext.len()];
        }
    }
    name
}

impl App {
    /// 是否认为光标位于窗口内：收到过鼠标移动，且此后没有按光标离开处理。
    pub(crate) fn cursor_inside(&self) -> bool {
        self.pointer.cursor_inside
    }

    /// 处理光标离开窗口：清除悬停状态。
    pub(crate) fn cursor_left(&mut self) {
        let prev_header_tools = self.closed_header_tools_present();
        self.pointer.cursor_inside = false;
        if self.overlays.alert.is_some() || self.overlays.form_dialog.is_some() {
            self.request_overlay_redraw();
        }
        self.set_hover(Hover::None);
        if self.closed_header_tools_present() != prev_header_tools {
            self.track_modules();
            self.relayout();
            self.request_redraw();
        }
    }

    /// 告诉渲染器窗口是否在前台（有焦点且没有被完全遮住）：转入后台时马上把空闲的呈现缓冲
    /// 标成可清除。
    ///
    /// 测量模式下窗口不激活、完全透明，系统把它当作在后台；仍按前台处理，测得的内存与平时
    /// 使用时可比。
    pub(super) fn update_foreground(&mut self, foreground: bool) {
        if let Some(renderer) = &mut self.frame.renderer {
            renderer.set_foreground(foreground || self.frame.bench.silent());
        }
    }

    /// 设置窗口标题（任务栏中显示的名字）。
    pub(in crate::app) fn set_window_title(&self, title: &str) {
        if let Some(window) = &self.window.handle {
            window.set_title(title);
        }
    }

    /// 关闭窗口：立即隐藏，由应用层在处理完当前事件后去掉。
    pub(in crate::app) fn hide_window(&mut self) {
        if let Some(window) = &self.window.handle {
            window.set_visible(false);
        }
        self.window.closed = true;
    }

    /// 打开 `targets` 里的文件（目录跳过：已经是本窗口的目录），`文件:行:列` 跳到该位置，再把
    /// 窗口切到前台。
    pub(crate) fn open_files(&mut self, targets: &[crate::cli::Target]) {
        if !targets.iter().any(|t| self.is_folder(&t.path))
            && let Some(first_file) = targets.first().map(|t| t.path.as_path())
        {
            let canon = dayleaf_config::files::canonicalize(first_file)
                .unwrap_or_else(|_| first_file.to_path_buf());
            if self
                .editor
                .root()
                .is_none_or(|root| !canon.starts_with(root))
                && let Some(ws_root) = self.state.recorded_workspace_for(first_file)
                && self.writing_workspace()
                && self
                    .link
                    .shared
                    .window_with(&ws_root, self.link.key)
                    .is_none()
                && self.switch_folder_for(&ws_root, targets)
            {
                self.raise();
                return;
            }
        }
        let mut opened_file = false;
        for target in targets {
            if self.is_folder(&target.path) {
                continue;
            }
            opened_file = true;
            self.open_path(&target.path);
            if self.writing_workspace() && target.line.is_none() {
                self.when_loaded(|app| {
                    if app.editor.active().is_some_and(|doc| {
                        doc.preview_kind() == Some(dayleaf_editor::PreviewKind::Markdown)
                            && doc.preview_mode() != dayleaf_editor::PreviewMode::Preview
                    }) {
                        app.set_preview_mode(dayleaf_editor::PreviewMode::Preview);
                    }
                });
            }
            self.note_opened_file(&target.path);
            if let Some(line) = target.line {
                self.jump_to(line, target.col.unwrap_or(0), 0);
            }
        }
        if opened_file && self.active_is_markdown() && self.outline_view_available() {
            self.open_sidebar_outline_for_markdown();
            self.panels.sidebar.motion = None;
        } else if self.state.sidebar_outline && self.outline_view_available() {
            if self.panels.sidebar.view == crate::layout::SidebarView::Files {
                self.restore_sidebar_view();
            }
            if self.editor.workspace.is_none() && self.active_is_markdown() {
                self.set_sidebar(true);
            }
        } else if self.editor.workspace.is_none() && self.panels.sidebar.visible {
            self.set_sidebar(false);
        }
        self.raise();
    }

    /// 窗口是否完全看不见（见 `occluded`）；看得见时，或者测量时（窗口透明，系统当它看不见）
    /// 为假。
    pub(in crate::app) fn unseen(&self) -> bool {
        self.window.occluded && !self.frame.bench.silent()
    }

    /// 窗口变得完全看不见或又看得见（`WindowEvent::Occluded`）。
    pub(super) fn set_occluded(&mut self, occluded: bool) {
        self.window.occluded = occluded;
        let unseen = self.unseen();
        if unseen {
            self.preview.markdown.images.clear_recent();
        }
        if let Some(renderer) = &mut self.frame.renderer {
            renderer.set_occluded(unseen);
        }
        if !occluded {
            self.request_redraw();
        }
    }

    /// 本窗口的字体和字形缓存，给之后新开的窗口共用；还没有渲染器时为 `None`。
    pub(crate) fn shared_glyphs(&self) -> Option<dayleaf_render::SharedGlyphs> {
        self.frame.renderer.as_ref().map(Renderer::shared_glyphs)
    }

    /// 把窗口切到前台：最小化的还原。
    pub(crate) fn raise(&mut self) {
        if let Some(window) = &self.window.handle {
            window.set_minimized(false);
            window.focus_window();
        }
        self.request_redraw();
    }

    /// 整体界面布局预设（默认为清透文档 `Document`）。
    pub(crate) fn effective_layout_preset(&self) -> dayleaf_config::LayoutPreset {
        self.config.ui_layout_preset.unwrap_or_default()
    }

    /// 界面图标风格（智能 / 线性 / 填充），默认智能。
    pub(crate) fn effective_icon_style(&self) -> dayleaf_config::IconStyle {
        self.config.ui_icon_style.unwrap_or_default()
    }

    /// 是否在写作工作区的侧栏、面包屑与标题中隐藏 `.md` / `.markdown` 扩展名。
    pub(crate) fn hide_markdown_ext(&self) -> bool {
        #[cfg(test)]
        if self.panels.sidebar.legacy_chrome {
            return false;
        }
        if !self.writing_workspace() {
            return false;
        }
        self.config.ui_hide_markdown_extension != Some(false)
    }

    /// 按当前扩展名显示配置返回展示用文档标题。
    pub(crate) fn note_display_name<'a>(&self, name: &'a str) -> &'a str {
        if self.hide_markdown_ext() {
            strip_markdown_ext(name)
        } else {
            name
        }
    }

    /// 侧栏文件树右键菜单风格：笔记优先或传统文件树。
    pub(crate) fn effective_tree_menu_style(&self) -> dayleaf_config::TreeMenuStyle {
        #[cfg(test)]
        if self.panels.sidebar.legacy_chrome {
            return dayleaf_config::TreeMenuStyle::FileExplorer;
        }
        self.config
            .ui_tree_menu_style
            .unwrap_or(dayleaf_config::TreeMenuStyle::NoteFirst)
    }

    /// 当前生效的状态栏显示模式（隐藏 / 底部通栏 / 悬浮胶囊）。
    pub(crate) fn status_bar_mode(&self) -> dayleaf_config::StatusBarMode {
        if self.window.standalone_doc {
            return if self.window.standalone_status_bar {
                dayleaf_config::StatusBarMode::Floating
            } else {
                dayleaf_config::StatusBarMode::Hidden
            };
        }
        #[cfg(test)]
        if self.panels.sidebar.legacy_chrome && self.config.status_bar_mode.is_none() {
            return if self.config.status_bar != Some(false) {
                dayleaf_config::StatusBarMode::Bar
            } else {
                dayleaf_config::StatusBarMode::Hidden
            };
        }
        if let Some(mode) = self.config.status_bar_mode {
            return mode;
        }
        if let Some(on) = self.config.status_bar {
            return if on {
                dayleaf_config::StatusBarMode::Floating
            } else {
                dayleaf_config::StatusBarMode::Hidden
            };
        }
        if matches!(
            self.effective_layout_preset(),
            dayleaf_config::LayoutPreset::Workbench
        ) {
            dayleaf_config::StatusBarMode::Floating
        } else {
            dayleaf_config::StatusBarMode::Hidden
        }
    }

    /// 是否显示底部状态栏（`Bar` 或 `Floating` 任一非隐藏模式）。
    pub(crate) fn status_bar_shown(&self) -> bool {
        self.status_bar_mode() != dayleaf_config::StatusBarMode::Hidden
    }

    /// 配置是否允许显示左上角主菜单按钮（`ui.menuButton`，默认显示）。
    pub(crate) fn app_menu_button_shown(&self) -> bool {
        self.config.ui_menu_button != Some(false)
    }

    /// 返回从本窗口打开的新窗口的位置（外框左上角，物理像素）和本窗口的缩放比例：比本窗口往
    /// 右下错开，形成层叠。
    ///
    /// 本窗口最小化时按最小化之前正常显示的位置（`WindowState::frame`）错开：最小化期间系统报告的位置
    /// 不在屏幕上，Windows 上为 (-32000, -32000)。本窗口隐藏，或最小化且没有记下正常显示的位置时
    /// 返回 `None`，新窗口改用上次关闭窗口时记下的位置。
    pub(crate) fn cascade_from(&self) -> Option<((f64, f64), f64)> {
        let window = self.window.handle.as_ref()?;
        if self.window.closed {
            return None;
        }
        let (at, scale) = if window.is_minimized() == Some(true) {
            let frame = self.window.frame?;
            (frame.position?, frame.scale)
        } else {
            let at = window.outer_position().ok()?;
            ((f64::from(at.x), f64::from(at.y)), window.scale_factor())
        };
        Some((super::placement::cascaded(at, scale), scale))
    }

    /// 窗口建不起来（系统窗口或渲染器）：还有别的窗口时只放弃这一个（标成关掉，应用层去掉它），
    /// 否则结束。
    pub(super) fn give_up_window(&mut self, event_loop: &ActiveEventLoop) {
        if self.settings.standalone || self.link.shared.others() {
            self.window.handle = None;
            self.window.closed = true;
        } else {
            event_loop.exit();
        }
    }

    /// 窗口是否处于全屏；隐藏的窗口不算。
    pub(crate) fn is_fullscreen(&self) -> bool {
        let window = self.window.handle.as_ref().filter(|_| !self.window.closed);
        window.is_some_and(|window| window.fullscreen().is_some())
    }

    /// 让窗口进入全屏。
    pub(crate) fn enter_fullscreen(&self) {
        if let Some(window) = &self.window.handle {
            window.set_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
        }
    }

    /// 切换无边框全屏状态。
    pub(in crate::app) fn toggle_fullscreen(&mut self) {
        let next = (!self.is_fullscreen()).then_some(winit::window::Fullscreen::Borderless(None));
        if let Some(window) = &self.window.handle {
            window.set_fullscreen(next);
        }
        self.relayout();
        self.request_redraw();
    }
}

/// 返回窗口所在显示器相邻两帧的间隔。
///
/// 查询不到刷新率，或刷新率低于 30 Hz 时按 60 Hz 计算。
pub(in crate::app) fn frame_interval(window: &Window) -> Duration {
    let millihertz = window
        .current_monitor()
        .and_then(|m| m.refresh_rate_millihertz())
        .filter(|&mhz| mhz >= 30_000)
        .unwrap_or(60_000);
    Duration::from_micros(1_000_000_000 / u64::from(millihertz))
}

/// 系统窗口及其状态：窗口句柄、是否有焦点、是否隐藏、是否由应用绘制窗口按钮、保存的位置。
pub struct WindowState {
    pub(in crate::app) handle: Option<Arc<Window>>,
    pub(in crate::app) always_on_top: bool,
    /// 是否为双击单篇文档打开的纯净独立文档窗口（默认隐藏侧栏与状态栏）。
    pub(crate) standalone_doc: bool,
    /// The window was opened from outside the app for one note, so its sidebar starts with the
    /// notes beside it.
    pub(crate) browse_nearby: bool,
    /// 纯净独立文档窗口内按当前窗口临时开关底部状态栏（不写入全局配置）。
    pub(crate) standalone_status_bar: bool,
    /// 是否由应用绘制标题栏和窗口按钮（见 `lifecycle::title_bar`）。
    pub(crate) controls: bool,
    /// 是否显示左上角主菜单按钮并响应单按 `Alt` 呼出。
    pub(crate) app_menu: bool,
    pub(crate) focused: bool,
    /// 窗口是否已关闭；应用层处理完当前事件后去掉它。
    pub(crate) closed: bool,
    /// 窗口正常显示（未最大化、全屏或最小化）时的大小和位置，关闭时记录。
    ///
    /// 最小化期间不更新；从最小化的窗口打开新窗口时按该位置错开（见 `App::cascade_from`）。
    pub(crate) frame: Option<dayleaf_config::WindowFrame>,
    /// 下一次记录 `frame` 的时刻（见 `App::window_frame_tick`）；没有待记录的变化时为 `None`。
    pub(in crate::app) frame_due: Option<Instant>,
    /// 窗口是否完全不可见（被遮挡、最小化或位于其他桌面）；不可见时不绘制，窗口画面标记为可清除。
    pub(in crate::app) occluded: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            handle: None,
            always_on_top: false,
            standalone_doc: false,
            browse_nearby: false,
            standalone_status_bar: false,
            controls: false,
            app_menu: false,
            focused: true,
            closed: false,
            frame: None,
            frame_due: None,
            occluded: false,
        }
    }
}
