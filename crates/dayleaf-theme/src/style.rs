//! Markdown 的排版参数。

/// 单个标题级别的几何参数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadingStyle {
    /// 字号相对正文的比例。
    pub scale: f32,
    /// 字重。
    pub weight: u16,
    /// 行高倍数。
    pub line_height: f32,
    /// 上外边距（em）。
    pub margin_top: f32,
    /// 下外边距（em）。
    pub margin_bottom: f32,
}

/// Markdown 排版参数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypesetStyle {
    /// 正文字号（逻辑像素）。
    pub font_size: f32,
    /// 正文行高倍数。
    pub line_height: f32,
    /// 段落间距（em）。
    pub paragraph_gap: f32,
    /// 正文最大宽度（逻辑像素）。
    pub content_width: f32,
    /// H1 到 H6 的排版样式。
    pub headings: [HeadingStyle; 6],
    /// 引用边线宽（逻辑像素）。
    pub quote_bar_width: f32,
    /// 引用全文缩进（逻辑像素）。
    pub quote_indent: f32,
    /// 行内代码字号比例。
    pub inline_code_scale: f32,
    /// 行内代码圆角。
    pub inline_code_radius: f32,
    /// 代码块字号比例。
    pub code_scale: f32,
    /// 代码块行高倍数。
    pub code_line_height: f32,
    /// 代码块四角的圆角，从左上起顺时针。
    pub code_radii: [f32; 4],
    /// 表格字号比例。
    pub table_scale: f32,
    /// 表格四角的圆角，从左上起顺时针。
    pub table_radii: [f32; 4],
    /// 列表项间距（em）。
    pub list_gap: f32,
    /// 分割线厚度。
    pub hr_height: f32,
}

impl TypesetStyle {
    /// Built-in "Dayleaf 紙" typography, in the proportions of the iOS app.
    pub const SHEET: Self = Self {
        font_size: 16.5,
        line_height: 1.85,
        paragraph_gap: 0.5,
        content_width: 760.0,
        headings: [
            heading(1.35),
            heading(1.20),
            heading(1.08),
            heading(1.0),
            heading(1.0),
            heading(1.0),
        ],
        quote_bar_width: 3.0,
        quote_indent: 14.0,
        inline_code_scale: 0.86,
        inline_code_radius: 5.0,
        code_scale: 0.86,
        code_line_height: 1.45,
        code_radii: [18.0, 6.0, 18.0, 6.0],
        table_scale: 0.875,
        table_radii: [14.0, 5.0, 14.0, 5.0],
        list_gap: 0.0,
        hr_height: 2.0,
    };
}

const fn heading(scale: f32) -> HeadingStyle {
    HeadingStyle {
        scale,
        weight: 700,
        line_height: 1.32,
        // A heading belongs to what follows it.
        margin_top: 1.1,
        margin_bottom: 0.2,
    }
}
