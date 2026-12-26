//! 浮起卡片的后置圆角修整与外侧阴影绘制。

use super::*;

/// 一层外侧柔和投影参数（逻辑像素）。
#[derive(Debug, Clone, Copy)]
pub struct ShadowLayer {
    /// 阴影扩散半径（逻辑像素）。
    pub blur: f32,
    /// 阴影向下偏移量（逻辑像素）。
    pub offset_y: f32,
    /// 阴影颜色与峰值不透明度。
    pub color: Color,
}

impl Frame<'_> {
    /// 在浮起卡片内容绘制完毕后一次性修整四角圆角（外侧填 `outer_bg`）并叠加外侧阴影。
    /// 卡片内部除四个圆角像素外不会被改写。
    pub fn finish_card(
        &mut self,
        card: Rect,
        radius: impl Into<Corners>,
        outer_bg: Color,
        shadows: &[ShadowLayer],
    ) {
        let radii = self.radii(radius);
        if card.w <= 0.0 || card.h <= 0.0 || (shadows.is_empty() && radii.iter().all(|&r| r <= 0.5))
        {
            return;
        }
        let s = self.scale;
        let card_px = card.to_pixels(s);
        let clip = self.limit.to_pixels_outer(s);
        let outer_argb = self.faded(outer_bg).argb();
        let mut raw = [canvas::RawShadow {
            blur: 0.0,
            offset_y: 0.0,
            color: 0,
            alpha: 0.0,
        }; 4];
        let mut count = 0usize;
        for layer in shadows.iter().take(raw.len()) {
            let color = self.faded(layer.color);
            if color.a <= 0.0 {
                continue;
            }
            let argb = color.argb();
            raw[count] = canvas::RawShadow {
                blur: (layer.blur * s).max(f32::EPSILON),
                offset_y: layer.offset_y * s,
                color: argb,
                alpha: ((argb >> 24) & 0xff) as f32,
            };
            count += 1;
        }
        let raw = &raw[..count];
        let side = raw.iter().map(|l| l.blur.ceil() as i32).max().unwrap_or(0) + 1;
        let top = raw
            .iter()
            .map(|l| (l.blur - l.offset_y).max(0.0).ceil() as i32)
            .max()
            .unwrap_or(0)
            + 1;
        let bottom = raw
            .iter()
            .map(|l| (l.blur + l.offset_y).max(0.0).ceil() as i32)
            .max()
            .unwrap_or(0)
            + 1;
        let settle_area = IRect {
            x0: card_px.x0 - side,
            y0: card_px.y0 - top,
            x1: card_px.x1 + side,
            y1: card_px.y1 + bottom,
        };
        self.settle(settle_area.intersect(clip));
        self.canvas
            .finish_card(card_px, radii, outer_argb, raw, clip);
    }
}
