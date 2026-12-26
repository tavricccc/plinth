//! 应用层对独立 [`dayleaf_cpui`] 声明式界面层的薄适配与主题注入入口。

pub(crate) use dayleaf_cpui::headless;
pub(crate) use dayleaf_cpui::{
    ButtonVariants, FluentBuilder, FrameInput, HitMap, InputModality, LaidOut, Node,
    PointPlacement, PopoverOptions, ScrollMetrics, Selectable, Sizable, SubmenuPlacement,
    SurfaceCache, TextAlign, TextBasis, UiCtx, VisibleWindow, Widget, box_, custom,
    custom_measured, custom_tinted, divider, hstack, hstack_rev, layout, place_at_point,
    place_below_or_above, place_submenu, render, render_with_input, spacer, text, virtual_list,
    vstack,
};

/// 由界面字号与字体度量构造 [`TextBasis`]。
pub(crate) fn text_basis(ui_size: f32, metrics: dayleaf_render::Metrics) -> TextBasis {
    TextBasis {
        ui_size,
        x_height: metrics.x_height,
        cap_height: metrics.cap_height,
    }
}

/// 注入主题后的 `dayleaf-cpui` 通用组件重导出入口。
pub(crate) mod widgets {
    pub(crate) use dayleaf_cpui::widgets::{
        BadgeTone, Button, ButtonKind, ButtonSpec, Checkbox, FilterPill, IconButton, Keycap,
        ListItem, SearchChromeState, chevron, chip, dialog_footer, dialog_header, field_slot,
        paint_keycap, paint_segment_track,
    };
}
