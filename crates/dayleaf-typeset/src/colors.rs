//! 文档的配色。

use dayleaf_render::Color;
use dayleaf_theme::{Palette, PaperTokens};

/// 排版用到的颜色，由配色推出来，换深浅或强调色时跟着变。
#[derive(Clone, Copy)]
pub struct Colors {
    /// 正文、标题和引用的颜色。
    pub text: Color,
    /// 次要颜色，六级标题、提示块的说明用。
    pub muted: Color,
    /// 链接颜色：强调色的文字。
    pub(super) link: Color,
    /// 边框、分隔线的颜色。
    pub(super) border: Color,
    /// 行内代码的底色。
    pub(super) code_inline: Color,
    /// 代码块的底色，编辑时显示原文的代码框同样使用。
    pub(super) code_block: Color,
    /// 表格表头的底色。
    pub(super) table_head: Color,
    /// 表格外框的颜色：比分隔线（`border`）淡，表格不显得沉重。
    pub(super) table_frame: Color,
    /// 表格行之间横线的颜色：比外框更淡。
    pub(super) table_line: Color,
    /// 引用左侧的竖线。
    pub(super) quote_bar: Color,
    /// 分割线。
    pub(super) rule: Color,
    /// 高亮文字的底色。
    pub(super) highlight: Color,
}

impl Colors {
    /// 根据配色生成文档配色。
    pub fn new(palette: &Palette) -> Self {
        let tokens = PaperTokens::for_dark(palette.dark);
        Self {
            text: palette.text,
            muted: palette.text_muted,
            link: palette.accent,
            border: palette.text.alpha(if palette.dark { 0.2 } else { 0.13 }),
            code_inline: tokens.code_inline,
            code_block: tokens.code_block,
            table_head: tokens.table_head,
            table_frame: tokens.table_frame,
            table_line: tokens.table_line,
            quote_bar: palette.accent_fill.alpha(0.35),
            rule: tokens.rule,
            highlight: tokens.highlight,
        }
    }
}
