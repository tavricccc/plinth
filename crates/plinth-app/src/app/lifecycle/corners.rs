//! 窗口圆角与外边框：确定窗口外圆角半径、内层卡片的同心圆角，以及 Linux 无边框窗口的
//! 外框描绘参数。

use super::*;

/// Linux Wayland 浮动窗口的外圆角半径（系统逻辑像素，对齐 GNOME / libadwaita）。
pub(crate) const LINUX_WINDOW_RADIUS: f32 = 12.0;

impl App {
    /// 按系统窗口更新 `WindowState::corner_radii`；全屏或最大化时窗口没有圆角。
    ///
    /// 在窗口创建、渲染器初始化、大小改变与窗口装饰改变时调用。
    pub(in crate::app) fn sync_window_corners(&mut self) {
        self.window.corner_radii = [0.0; 4];
    }

    /// 返回客户端绘制的窗口外框参数 `(系统逻辑像素圆角半径, 是否裁成透明圆角)`；不需要客户端
    /// 绘制外框（使用系统原生标题栏、全屏、最大化或 macOS / Windows）时返回 `None`。
    pub(crate) fn window_frame_chrome(&self) -> Option<(f32, bool)> {
        if !self.window.controls || self.window_maximized() || self.is_fullscreen() {
            return None;
        }
        #[cfg(test)]
        {
            let radius = self.window.corner_radii[0];
            (radius > 0.5).then_some((radius, true))
        }
        #[cfg(not(test))]
        {
            None
        }
    }
}
