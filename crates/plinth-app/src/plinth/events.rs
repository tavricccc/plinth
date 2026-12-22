//! `winit` 事件循环分发（`ApplicationHandler` 实现）。

use super::*;

impl ApplicationHandler<Envelope> for Plinth {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        for slot in self.windows.iter_mut().chain(&mut self.settings) {
            slot.app.resumed(event_loop);
        }
        self.after_event(event_loop);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, envelope: Envelope) {
        match envelope.event {
            UserEvent::Launched(launch, answer) => self.launched(event_loop, launch, answer),
            UserEvent::Opened(targets) => self.opened(event_loop, &targets),
            UserEvent::UpdateFound(version) => {
                *self.shared.update.borrow_mut() = version;
                for slot in self.windows.iter_mut().chain(&mut self.settings) {
                    slot.app.request_redraw();
                }
            }
            UserEvent::UpdateState(state) => {
                *self.shared.update_state.borrow_mut() = state;
                for slot in self.windows.iter_mut().chain(&mut self.settings) {
                    slot.app.request_redraw();
                }
            }
            // 设置是各窗口同步的，看哪个窗口都一样。
            UserEvent::UpdateTick => {
                let on = self
                    .windows
                    .first()
                    .is_some_and(|slot| slot.app.config.update_auto_check != Some(false));
                if on {
                    crate::updates::check();
                }
            }
            event => {
                // 发出事件的窗口已经关掉了：后台任务的结果没有窗口接收，直接丢弃。
                let to = if matches!(event, UserEvent::MenuCommand(_))
                    && envelope.to == Recipient::Active
                {
                    self.menu_window
                        .map_or(Recipient::Active, Recipient::Window)
                } else {
                    envelope.to
                };
                if let Some(app) = self.recipient(to) {
                    app.user_event(event_loop, event);
                }
            }
        }
        self.after_event(event_loop);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(key) = self.key_of(id) else {
            return;
        };
        // 右键菜单可以在没有焦点的窗口上弹出，菜单项选中的结果交给当前窗口：按下鼠标的窗口
        // 也算当前窗口，菜单的结果才回到弹出它的那个窗口。
        if matches!(
            event,
            WindowEvent::Focused(true)
                | WindowEvent::MouseInput {
                    state: ElementState::Pressed,
                    ..
                }
        ) {
            self.menu_window = Some(key);
            if self.settings.as_ref().is_none_or(|slot| slot.key != key) {
                self.active = Some(key);
            }
        }
        // 光标同一时刻只位于一个窗口上：某个窗口在光标处位于最上层并收到移动时，其余仍认为光标
        // 在内的窗口按光标离开处理。被遮挡的窗口不一定再收到移动或离开事件。
        if matches!(event, WindowEvent::CursorMoved { .. })
            && self.by_key(key).is_some_and(|app| app.under_cursor())
        {
            for slot in self.windows.iter_mut().chain(&mut self.settings) {
                if slot.key != key && slot.app.cursor_inside() {
                    slot.app.cursor_left();
                }
            }
        }
        if let Some(app) = self.by_key(key) {
            app.window_event(event_loop, id, event);
        }
        self.after_event(event_loop);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let wake = self.next_wake();
        let ask = self.windows.iter().any(|slot| slot.app.asks_before_quit());
        self.shared.ask_on_quit.store(ask, Ordering::Relaxed);
        event_loop.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn exiting(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(mut settings) = self.settings.take() {
            settings.app.close_settings();
        }
        // 当前窗口最后记现场：下次启动打开的是它的目录（`State::last`）。
        let active = self.active_key();
        self.windows.sort_by_key(|slot| Some(slot.key) == active);
        for slot in &mut self.windows {
            slot.app.exiting(event_loop);
        }
        self.remember_windows();
    }
}
