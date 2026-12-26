//! 不依赖渲染的交互原语，供补全列表、快速打开面板、弹出菜单和对话框共用：列表的键盘移动
//! （[`step_index`]）与键入跳转（[`find_typeahead_match`]），以及级联子菜单的走廊保护
//! （[`SafePolygon`]）。

mod list_nav;
mod safe_polygon;

pub use list_nav::{find_typeahead_match, step_index};
pub use safe_polygon::SafePolygon;
