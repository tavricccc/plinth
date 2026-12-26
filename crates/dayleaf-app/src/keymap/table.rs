//! 键位表中的一条绑定。

use super::*;

/// 一条绑定：在 `when` 范围内按下该键（或该组合键）执行 `action`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    /// 要执行的命令。
    pub action: Action,
    /// 第一段按键。
    pub first: Stroke,
    /// 组合键的第二段；单按即可触发时为 `None`。
    pub second: Option<Stroke>,
    /// 生效范围。
    pub when: When,
}

impl Binding {
    /// 返回绑定的显示文字；两段组合键的两段之间用空格连接。
    pub fn label(&self) -> String {
        match self.second {
            Some(second) => format!("{} {}", self.first.label(), second.label()),
            None => self.first.label(),
        }
    }

    /// 返回带视觉留白的绑定文字，供「快捷键」设置页胶囊展示。
    pub fn spaced_label(&self) -> String {
        match self.second {
            Some(second) => format!("{}  {}", self.first.spaced_label(), second.spaced_label()),
            None => self.first.spaced_label(),
        }
    }
}
