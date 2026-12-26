//! 事件循环：处理窗口事件和后台送回的事件，并安排下一次唤醒。

use dayleaf_config::WindowFrame;

use super::placement::{
    DEFAULT_HEIGHT, DEFAULT_WIDTH, MIN_HEIGHT, MIN_WIDTH, NEARBY_WIDTH, place, screens,
};
use super::*;

impl ApplicationHandler<UserEvent> for App {
    /// 在事件循环结束前保存会话状态；关闭窗口和退出都经由此处。
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.prepare_exit();
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.handle.is_some() {
            return;
        }

        let settings = self.settings.standalone;
        let standalone_doc = self.window.standalone_doc;
        let title = if settings {
            dayleaf_i18n::t!("settings-title")
        } else if standalone_doc {
            self.editor
                .active()
                .and_then(|d| d.path.as_deref()?.file_name()?.to_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(crate::layout::PRODUCT_NAME)
        } else {
            self.editor
                .workspace
                .as_ref()
                .map_or(crate::layout::PRODUCT_NAME, |w| w.name.as_str())
        };
        let saved = self.saved_window_frame();
        // A folder that remembers where its own window was opens there again. Any other window
        // opened from an existing one uses the last recorded size and sits beside its source.
        // Both positions are checked against the current screens.
        let screens = screens(event_loop);
        let own = self
            .folder_window_frame()
            .filter(|frame| place(frame, &screens).position.is_some());
        let (default_w, default_h) = if standalone_doc {
            (660.0, 880.0)
        } else {
            (DEFAULT_WIDTH, DEFAULT_HEIGHT)
        };
        let cascade = self.opening.cascade.take().map(|(at, scale)| WindowFrame {
            position: Some(at),
            scale,
            maximized: false,
            ..saved.unwrap_or(WindowFrame {
                position: None,
                width: default_w,
                height: default_h,
                scale,
                maximized: false,
            })
        });
        let frame = own.or(cascade).or(saved);
        let placed = frame.map(|frame| place(&frame, &screens));
        let (width, height) = if settings {
            let side = f64::from(crate::theme::SETTINGS_W);
            (side, side)
        } else {
            placed.map_or((default_w, default_h), |p| (p.width, p.height))
        };
        // The list beside the note needs room of its own.
        let width = if standalone_doc
            && self.nearby_notes_open()
            && width < f64::from(crate::theme::SIDEBAR_AUTO_HIDE_WIDTH)
        {
            NEARBY_WIDTH
        } else {
            width
        };
        let min = if settings {
            (620.0, 410.0)
        } else {
            (MIN_WIDTH, MIN_HEIGHT)
        };
        let mut attributes = Window::default_attributes()
            .with_title(title)
            .with_inner_size(LogicalSize::new(width, height))
            .with_min_inner_size(LogicalSize::new(min.0, min.1))
            .with_theme(forced_theme(&self.theme_choice))
            .with_visible(false);
        let settings_owner = self.opening.settings_owner.take();
        // 先在来源窗口所在的显示器上创建，原生边框与缩放比例确定后再按实际外框居中。
        if let Some(owner) = &settings_owner
            && owner.is_minimized() != Some(true)
            && let Ok(at) = owner.outer_position()
        {
            let at = owner.current_monitor().map_or(at, |m| m.position());
            attributes = attributes.with_position(at);
        }
        if let (Some(frame), Some(placed)) = (frame, placed) {
            attributes = attributes.with_maximized(frame.maximized);
            if let Some(at) = placed.position {
                attributes =
                    attributes.with_position(winit::dpi::PhysicalPosition::new(at.0, at.1));
            }
        }

        // 由应用绘制标题栏时不使用系统的边框和标题栏（见 `App::sync_title_bar`）。
        self.sync_title_bar();
        attributes = attributes.with_decorations(!self.window.controls);
        // Windows 上去除系统边框的窗口默认没有阴影，与其他窗口重叠时无法区分边界。
        {
            use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
            attributes = attributes.with_undecorated_shadow(true);
            // 图标由构建脚本嵌入可执行文件；窗口类没有默认图标，需要在此处指定。
            if let Ok(icon) = winit::window::Icon::from_resource(1, None) {
                attributes = attributes
                    .with_window_icon(Some(icon.clone()))
                    .with_taskbar_icon(Some(icon));
            }
        }

        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(e) => {
                eprintln!("dayleaf: 无法创建窗口：{e}");
                self.give_up_window(event_loop);
                return;
            }
        };

        if let Some(owner) = settings_owner {
            super::placement::center_settings(&window, &owner);
        }

        // 窗口初始即为最大化时无法测量还原后的大小，先使用记录的大小。
        self.window.frame = saved;

        // 没有固定主题时读取系统当前的外观，此后系统切换外观时会收到 `ThemeChanged`。
        let dark = match forced_theme(&self.theme_choice) {
            Some(theme) => theme == Theme::Dark,
            None => window.theme() != Some(Theme::Light),
        };
        self.select_theme(dark);

        let [mono, ui, body, heading, body_cjk, heading_cjk, mono_cjk] = self.font_specs();

        // 配置中的字体找不到或无法绘制时仍使用默认字体启动，并提示用户；否则手动修改配置时写错
        // 字体名，用户只能看到设置未生效而不知道原因。仅在配置了字体时才解析字体。
        // 列表中的字体逐个检查，提示第一个不可用的。
        let missing: Vec<String> = [
            ("editor.font", &self.config.editor_font),
            ("ui.font", &self.config.ui_font),
            ("markdown.bodyFont", &self.config.markdown_body_font),
            ("markdown.headingFont", &self.config.markdown_heading_font),
        ]
        .into_iter()
        .filter_map(|(key, value)| {
            let (_, name, _) = unusable_font(value)?;
            Some(dayleaf_i18n::t!(
                "workspace-font-missing-item",
                key = key,
                name = name
            ))
        })
        .collect();

        // 同一进程中新开的窗口复用来源窗口的字体和字形缓存，两者配置相同，无需重新加载。
        let renderer = match self.opening.glyphs_from.take() {
            Some(glyphs) => Renderer::with_glyphs(window.clone(), self.palette.frame_bg, glyphs),
            _ => Renderer::new(
                window.clone(),
                self.palette.frame_bg,
                dayleaf_render::FontSet {
                    mono: &mono,
                    ui: &ui,
                    body: &body,
                    heading: &heading,
                    body_cjk: &body_cjk,
                    heading_cjk: &heading_cjk,
                    mono_cjk: &mono_cjk,
                },
                self.font_weight(),
            ),
        };
        let renderer = match renderer {
            Ok(renderer) => renderer,
            Err(e) => {
                eprintln!("dayleaf: 无法初始化渲染：{e}");
                self.give_up_window(event_loop);
                return;
            }
        };

        self.frame.renderer = Some(renderer);
        self.measure_fonts();
        self.window.handle = Some(window.clone());
        self.touch.window_input = crate::windows::WindowInput::new(&window);
        self.note_window_frame();
        window.set_ime_allowed(true);
        self.sync_zoom();
        if !settings {
            self.install_system_hooks();
            // 启动时恢复的目录在事件循环创建之前打开，此时才能开始监视、恢复侧栏。
            self.watch_folder();
            self.restore_sidebar_for_window();
        }

        if self.editor.active.is_none()
            && self.editor.workspace.is_some()
            && self.panels.sidebar.visible
        {
            self.focus = Focus::Tree;
        }

        self.announce_readonly();

        if !missing.is_empty() {
            let fonts = missing.join(dayleaf_i18n::t!("workspace-list-separator"));
            let message = match crate::keymap::shortcut(crate::keymap::Action::Settings) {
                Some(key) => {
                    dayleaf_i18n::t!("workspace-font-missing-key", fonts = fonts, key = key)
                }
                None => dayleaf_i18n::t!("workspace-font-missing", fonts = fonts),
            };
            eprintln!("dayleaf: {message}");
            self.notify(NoticeKind::Warning, message);
        }

        self.relayout();
        self.ensure_caret_visible();

        // 先在尚未显示的窗口上绘制第一帧，再显示窗口，避免出现一帧白屏。
        self.redraw();
        self.sync_window_input();

        window.set_visible(true);
        if std::mem::take(&mut self.opening.fullscreen) {
            self.enter_fullscreen();
        }

        {
            let redraw = window.clone();
            self.frame.display_link = crate::windows::DisplayLink::new(
                super::window::frame_interval(&window),
                move || {
                    redraw.request_redraw();
                },
            );
        }

        window.request_redraw();
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        self.handle_event(event);
    }

    fn window_event(&mut self, _event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested if self.settings.standalone => self.close_settings(),
            WindowEvent::CloseRequested => self.request_close_window(),
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::Moved(_) => {
                // 窗口移动后，此前的按下不再参与顶栏双击的判定。触摸拖动窗口时系统接管输入，
                // 抬手事件可能不再送达，因此在此结束触摸。
                self.pointer.title_click = None;
                self.cancel_touch();
                self.window_frame_changed();
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.cancel_touch();
                self.window_frame_changed();
                let rescaled = self.frame.renderer.as_mut().is_some_and(|renderer| {
                    let before = renderer.scale_factor();
                    renderer.resize();
                    renderer.scale_factor() != before
                });
                if rescaled {
                    self.measure_fonts();
                }

                self.relayout();
                self.clamp_scroll();
                // 拖动边缘时窗口大小每改变一次，winit 同步发出该事件：在此同步绘制，新画面与窗口
                // 大小同时显示，不会在下一轮事件循环之前停留在上一帧的画面。
                self.request_redraw();
                self.redraw();
            }
            // 配置中固定了主题时不跟随系统外观。
            WindowEvent::ThemeChanged(theme) => {
                if self.theme_choice == ThemeChoice::Auto {
                    self.set_theme(theme);
                }
            }
            WindowEvent::Focused(focused) => {
                self.window.focused = focused;
                self.update_foreground(focused);
                // 离开窗口时停止录制按键，菜单项的快捷键随之恢复，不影响别的窗口和应用。
                if !focused {
                    self.taps.clear();
                    self.cancel_touch();
                    self.set_recording(false);
                    self.cancel_switch();
                }

                if focused {
                    #[cfg(not(test))]
                    {
                        self.sync_profiles = dayleaf_config::sync::SyncProfiles::load();
                    }
                    self.check_disk();
                    self.reset_blink();
                    // 其他 dayleaf 窗口可能修改了最近列表，重新读取后开始页和项目菜单显示最新内容。
                    if let Some(path) = &self.store.state_path {
                        self.state = State::load_from(path);
                    }
                } else {
                    let ids: Vec<DocumentId> = self.editor.documents.iter().map(|d| d.id).collect();
                    self.auto_save(&ids);
                    // 保存之后马上同步，其他设备上马上能看到。
                    self.auto_sync(Instant::now());
                    self.drop_drags();
                }

                self.request_redraw();
            }
            // 窗口被完全遮挡、最小化或移到其他桌面时同样视为后台，恢复时按焦点状态处理。
            // 完全不可见时不绘制，并将呈现缓冲标记为可清除（打开多个窗口时只有可见窗口占用缓冲）；
            // 重新可见时立即重绘一帧。测量时窗口透明，系统将其视为不可见，此时仍然绘制。
            WindowEvent::Occluded(occluded) => {
                if occluded {
                    self.cancel_touch();
                }
                self.update_foreground(!occluded && self.window.focused);
                self.set_occluded(occluded);
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.pointer.modifiers = modifiers.state();
                self.switcher_modifiers();
                // 拖动文件树项时按下、松开 `Alt` 在移动与复制之间切换，放置目标和拖动卡片随之更新。
                if self.tree_dragging().is_some() {
                    let (x, y) = self.pointer.mouse;
                    self.drag_tree_item(x, y);
                }
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => {
                self.on_key(&event);
            }
            WindowEvent::Ime(ime) => self.on_ime(ime),
            WindowEvent::Touch(touch) => self.on_touch(touch),
            // 有接触点时指针位置由接触点决定；由触摸提升的鼠标事件不得再次触发点击或改变拖动目标。
            WindowEvent::CursorMoved { .. }
            | WindowEvent::CursorLeft { .. }
            | WindowEvent::MouseInput { .. }
            | WindowEvent::MouseWheel { .. }
                if self.touch_blocks_mouse() => {}
            // 窗口在光标所在位置被其他窗口遮挡时不响应移动，悬停状态按光标离开处理。
            WindowEvent::CursorMoved { position, .. } => {
                self.frame.frame_log.pointer_moved();
                self.pointer.cursor_inside = true;
                let scale = self
                    .frame
                    .renderer
                    .as_ref()
                    .map_or(1.0, Renderer::scale_factor);
                self.on_mouse_move(position.x as f32 / scale, position.y as f32 / scale);
            }
            WindowEvent::CursorLeft { .. } => self.cursor_left(),
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button,
                ..
            } => self.on_mouse_down(button),
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button,
                ..
            } => self.on_mouse_up(button),
            WindowEvent::MouseWheel { delta, phase, .. } => self.on_wheel_event(delta, phase),
            WindowEvent::PinchGesture { delta, .. } => {
                if !self.json_pinch(delta as f32) {
                    self.diagram_view_pinch(delta as f32);
                    self.pdf_pinch(delta as f32);
                    self.picture_pinch(delta as f32);
                }
            }
            WindowEvent::HoveredFile(path) if !self.settings.standalone => self.hover_file(&path),
            WindowEvent::HoveredFileCancelled if !self.settings.standalone => self.end_file_hover(),
            WindowEvent::DroppedFile(path) if !self.settings.standalone => self.drop_file(&path),
            _ => {}
        }
    }
}

impl App {
    /// 处理送回事件循环的事件 `event`。
    ///
    /// 提示框由窗口自行绘制时，选中按钮的事件同样直接交给此处。
    pub(in crate::app) fn handle_event(&mut self, event: UserEvent) {
        match event {
            UserEvent::Picked(kind, path) => self.on_picked(kind, path),
            UserEvent::Searched => self.poll_global(),
            UserEvent::FilesChanged => self.files_changed(),
            done @ (UserEvent::Reread
            | UserEvent::TreeScanned
            | UserEvent::LibraryScanned
            | UserEvent::NotebookSearchScanned
            | UserEvent::NoteLinksScanned
            | UserEvent::BaseScanned
            | UserEvent::BaseCoverDecoded
            | UserEvent::SpellScanned
            | UserEvent::PasteImagesLocalized
            | UserEvent::Saved
            | UserEvent::Loaded
            | UserEvent::Counted
            | UserEvent::BackedUp
            | UserEvent::Replaced
            | UserEvent::Wrapped) => self.finished(done),
            UserEvent::Rediffed => self.poll_rediffs(),
            UserEvent::ReloadFiles(files) => self.reload_files(files),
            UserEvent::CopiedImage(pixels) => self.finish_copy_image(pixels),
            UserEvent::CopiedFolderPrompt(prompt) => self.finish_folder_prompt(prompt),
            UserEvent::Outline => self.poll_outline(),
            UserEvent::ReplaceAllConfirmed(plan) => self.replace_all_confirmed(&plan),
            UserEvent::CloseConfirmed(ok) => self.close_confirmed(ok),
            UserEvent::FolderDropAsk(path, into) => self.ask_folder_drop(&path, into),
            UserEvent::FolderDropped(path, into, add, remember) => {
                self.folder_drop_chosen(&path, into, add, remember);
            }
            UserEvent::Indexed => self.picker_indexed(),
            UserEvent::SaveChoice(choice) => self.answer_save_prompt(choice),
            UserEvent::Overwrite(id, choice) => self.answer_overwrite(id, choice),
            UserEvent::RecreateDeleted(id) => {
                self.save_by_id(id);
            }
            // 应用层在将事件分发给窗口之前已处理。
            UserEvent::Launched(_, answer) => {
                let _ = answer.send(false);
            }
            UserEvent::UpdateFound(_) | UserEvent::UpdateTick | UserEvent::UpdateState(_) => {}
            UserEvent::Move(paths, dir, never_ask) => self.confirm_move(&paths, &dir, never_ask),
            UserEvent::OpenFolderIn(path, new_window, never_ask) => {
                self.open_folder_in(&path, new_window, never_ask);
            }
            UserEvent::Pasted(done, failure, copying) => {
                self.copy_finished(&copying);
                self.pasted_into_tree(done, failure);
            }
            UserEvent::Copied(copies, failures, copying) => {
                self.copy_finished(&copying);
                self.copied_into_tree(copies, failures);
            }
            UserEvent::Delete(paths, permanent) => self.delete_entries(&paths, permanent),
            UserEvent::ImportOutsideImages(images) => self.copy_outside_images(images),
            UserEvent::OutsideImagesCopied(root, copied, failed) => {
                self.link_copied_images(&root, copied, failed);
            }
            UserEvent::ApplyLinkRewrites(plan) => self.apply_link_rewrites(*plan),
            UserEvent::DropFileChoice(path, insert_link, remember) => {
                self.finish_drop_file_choice(&path, insert_link, remember);
            }
            UserEvent::StdinRead => self.poll_stdin(),
            UserEvent::ReopenEncoding(id, encoding) => self.reopen_with_encoding(id, encoding),
            UserEvent::SyncDone(outcome) => self.finish_sync_workspace(*outcome),
            UserEvent::ImportDone(outcome) => self.finish_import_done(*outcome),
            UserEvent::ExportDone(outcome) => self.finish_export_done(*outcome),
            UserEvent::PrintDone(outcome) => self.finish_print_done(*outcome),
            UserEvent::PurgeTrash(item) => self.finish_trash_item(&item, true),
            UserEvent::TrashDone(outcome) => self.finish_delete_entries(*outcome),
            UserEvent::ImageReady => self.poll_images(),
        }
    }

    /// 在事件循环空闲之前处理到期的提示、光标闪烁、动画和后台轮询。
    ///
    /// 返回本窗口下一次唤醒的时刻；无需唤醒时返回 `None`。应用层取各窗口中最早的时刻（见
    /// [`crate::dayleaf`]）。窗口何时退出由应用层决定，本窗口只设置 `Closing::quit_requested`。
    pub(crate) fn tick(&mut self) -> Option<Instant> {
        self.advance_save_all();
        let now = Instant::now();
        self.track_navigation();

        if self.status.until.is_some_and(|t| now >= t) {
            self.status.message = None;
            self.status.until = None;
            self.request_redraw();
        }

        if self.notice.until.is_some_and(|t| now >= t) {
            // 到期后原地淡出；淡出期间按钮不可点击。
            let (message, action) = self.clear_notice();
            let label = action.map(|a| a.label());
            self.notice.leaving = match (message, self.clock(POPUP_OUT)) {
                (Some(message), Some(clock)) => Some(NoticeGhost {
                    kind: self.notice.kind,
                    message,
                    label,
                    clock,
                }),
                _ => None,
            };
            self.request_redraw();
        }

        let on_pill = self.pointer.cursor_inside
            && (self.writing.notice_hit.pill).contains(self.pointer.mouse.0, self.pointer.mouse.1);
        if let Some(notice) = &mut self.writing.notice {
            if on_pill {
                notice.hold(now);
            }
            if now >= notice.until() {
                self.writing.notice = None;
                self.writing.notice_undo = None;
                self.request_redraw();
            }
        }

        if self.settings.copied.is_some_and(|(_, until)| now >= until) {
            self.settings.copied = None;
            self.request_redraw();
        }

        let mut wake = [
            self.status.until,
            self.notice.until,
            self.settings.copied.map(|(_, until)| until),
            // Wakes for the start of the fade as well, whose frames follow by themselves.
            (self.writing.notice.as_ref()).map(|notice| match notice.until() - POPUP_OUT {
                fade if now < fade => fade,
                _ => notice.until(),
            }),
            self.touch_tick(now),
        ]
        .into_iter()
        .flatten()
        .min();

        let pdf_tools = self.pdf_tools_tick(now);
        earliest(&mut wake, pdf_tools);
        let typst = self.typst_tick(now);
        earliest(&mut wake, typst);
        // 当前标签正在读取且保留上一帧未绘制时，到期仍未读取完成则绘制「正在读取」。
        if self.disk.loads.held {
            match self.holding_frame(now) {
                Some(until) => earliest(&mut wake, Some(until)),
                None => {
                    self.disk.loads.held = false;
                    self.request_redraw();
                }
            }
        }
        earliest(&mut wake, self.reading_tick(now));
        earliest(&mut wake, self.auto_save_tick(now));
        earliest(&mut wake, self.auto_sync_tick(now));
        earliest(&mut wake, self.saved_notice_tick(now));
        earliest(&mut wake, self.status_fade_tick(now));
        let copying = self.copy_tick(now);
        earliest(&mut wake, copying);

        let tooltip_at = self
            .overlays
            .tooltip
            .since
            .map(|since| since + TOOLTIP_DELAY);

        if self.pointer.hover.has_tooltip() && !self.overlays.tooltip.shown {
            let show = tooltip_at.is_none_or(|at| now >= at);

            if show {
                self.overlays.tooltip.shown = true;
                self.request_redraw();
            } else {
                earliest(&mut wake, tooltip_at);
            }
        }
        earliest(&mut wake, self.block_handle_hover_tick(now));

        // 后台线程唤醒界面的事件经过节流，被丢弃的最后一批结果要等到下一个有匹配的文件或搜索
        // 结束才会送达。因此搜索进行中按 `GLOBAL_POLL` 的间隔主动收取结果，
        // 避免列表长时间停留在不完整的状态。
        if self.panels.global.engine.is_running() {
            self.poll_global();
            earliest(&mut wake, Some(now + GLOBAL_POLL));
        }

        // 全局搜索的条件变化后，延迟 `SEARCH_DELAY` 到达 `global.due` 再开始搜索，合并连续的输入。
        if let Some(due) = self.panels.global.due {
            if now >= due {
                self.run_global_search();
            } else {
                earliest(&mut wake, Some(due));
            }
        }

        // 光标闪烁的定时唤醒需要同时满足：窗口有焦点、窗口可见（被完全遮挡时不绘制）、焦点位于
        // 可输入位置、当前文档可以编辑文字（或光标在差异里）、没有进行中的输入法组字；图片预览和
        // 无法打开的文件不显示光标。离上次输入超过 `BLINK_STOP` 后光标停在亮着的状态。
        let typing = self.takes_text();

        let blinking = now.duration_since(self.blink.epoch) < BLINK_STOP;

        if !self.window.focused {
            // 窗口没有焦点时不显示光标，也不停留在失焦前所处的闪烁相位。
            if self.blink.visible {
                self.blink.visible = false;
                self.sync_blink_redraw();
            }
        } else if !self.unseen() && typing && blinking && self.ime.preedit.is_empty() {
            let phase = now.duration_since(self.blink.epoch).as_millis() / BLINK.as_millis();
            let visible = phase.is_multiple_of(2);

            if visible != self.blink.visible {
                self.blink.visible = visible;
                self.sync_blink_redraw();
            }

            earliest(
                &mut wake,
                Some(self.blink.epoch + BLINK * (phase as u32 + 1)),
            );
        } else if !self.blink.visible {
            self.blink.visible = true;
            self.sync_blink_redraw();
        }

        earliest(&mut wake, self.tree_drag_tick(now));

        earliest(&mut wake, self.library_drag_tick(now));

        earliest(&mut wake, self.file_hover_tick(now));

        earliest(&mut wake, self.window_frame_tick(now));

        earliest(&mut wake, self.backup_tick(now));

        earliest(&mut wake, self.switcher_tick(now));

        earliest(&mut wake, self.changes_tick(now));

        earliest(&mut wake, self.sync_outline(now));

        // 停止绘制后处理空闲的呈现缓冲（每块与窗口大小相同）：
        // 标记为可清除或释放，无需等到下一次绘制。
        if let Some(renderer) = &mut self.frame.renderer
            && let Some(at) = renderer.purgeable_at()
        {
            if now >= at {
                renderer.make_idle_purgeable();
            } else {
                earliest(&mut wake, Some(at));
            }
        }

        earliest(&mut wake, self.scrollbar_tick(now));

        earliest(&mut wake, self.settings_scroll_tick(now));

        earliest(&mut wake, self.settings_demo_tick(now));

        earliest(&mut wake, self.bench_wheel_tick(now));

        earliest(&mut wake, self.markdown_image_tick(now));

        if let Some(at) = self.frame.next_frame {
            if now >= at {
                self.frame.next_frame = None;
                self.request_redraw();
            } else {
                earliest(&mut wake, Some(at));
            }
        }

        if self.frame.dirty
            && (self.scroll_input_live() || self.scroll.wheel.glide.is_some())
            && self
                .frame
                .display_link
                .as_ref()
                .is_some_and(|l| l.is_running())
        {
            self.frame.dirty = false;
        }

        if self.frame.dirty
            && !self.unseen()
            && let Some(window) = &self.window.handle
        {
            window.request_redraw();
        }

        wake
    }

    /// 在事件循环结束前收尾：等待后台保存完成，补写同意退出后的修改，记录会话状态。
    pub(crate) fn prepare_exit(&mut self) {
        // 等待后台保存的大文件写完，避免留下写入不完整的临时文件。
        self.wait_for_saves();
        // 先等待后台正在写入的备份落盘并回收失败记录，防止乐观记入 `backup.written` 的文档在退出时丢数据。
        self.collect_backups(true);
        // 同意退出后不再定时写备份，但其他窗口仍在询问期间本窗口的文档可能再被修改，因此按当前
        // 内容再写一次备份，使下次启动恢复最新内容。未经询问直接退出时（未保存的内容均已有
        // 备份，或系统注销、关机）同样按当前内容写一次，不丢失最近的修改。
        if self.backup_pending() {
            self.back_up_for_quit();
        }
        self.remember_window();
        self.save_session();
    }

    /// 光标闪烁状态变化时同步画面：光标在主编辑区且没有被浮层遮挡时只重绘它所在的一行，
    /// 否则重绘浮层或整个窗口。
    fn sync_blink_redraw(&mut self) {
        if self.caret_unobscured()
            && let Some(doc) = self.editor.active()
            && matches!(doc.tab_surface(), dayleaf_editor::TabSurface::Text)
            && doc.extra_selections().is_empty()
            && let Some(cursor) = self.ime.cursor
        {
            let band = Rect::new(
                self.layout.text.x,
                cursor.y - 2.0,
                self.layout.text.w,
                cursor.h + 4.0,
            )
            .intersect(self.layout.text);
            if band.w > 0.0 && band.h > 0.0 {
                self.request_damage_redraw(band);
                return;
            }
        }
        if (self.focus == Focus::Dialog && self.overlays.form_dialog.is_some())
            || (self.focus == Focus::Picker && self.picker_backdrop_eligible())
        {
            self.request_overlay_redraw();
        } else {
            self.request_redraw();
        }
    }
}

/// 将 `at` 并入下一次唤醒的时间，取两者中较早的一个；`at` 为 `None` 时不变。
fn earliest(wake: &mut Option<Instant>, at: Option<Instant>) {
    *wake = (*wake).into_iter().chain(at).min();
}
