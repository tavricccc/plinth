//! 在像素画布上绘制渐变的底层通道：矩形渐变与矢量蒙版渐变混合。

use super::{BLEND_COST, Canvas, IRect, blend, fit_area, rounded_distance, widest};
use crate::draw::gradient::{Fine, Layout, dither};
use crate::parallel;

/// 矢量栅格化蒙版的着色方式：纯色或渐变着色器。
#[derive(Clone, Copy)]
pub(crate) enum Ink<'a> {
    /// 非预乘纯色 `0xAARRGGBB`。
    Color(u32),
    /// 渐变着色器。
    Shade(Shade<'a>),
}

/// 绑定了采样色表与几何映射的渐变着色器。
#[derive(Clone, Copy)]
pub(crate) struct Shade<'a> {
    pub(crate) ramp: &'a [Fine],
    pub(crate) layout: Layout,
    /// `Bayer` 抖动图案的参考原点（渐变矩形的物理像素左上角）。
    pub(crate) origin: (i32, i32),
}

impl Shade<'_> {
    #[inline(always)]
    fn at(self, x: i32, y: i32) -> u32 {
        let color = self.ramp[self.layout.index(x as f32 + 0.5, y as f32 + 0.5)];
        dither(color, x - self.origin.0, y - self.origin.1)
    }
}

impl Canvas<'_> {
    /// 在 `area` 内用四角落各自圆角半径 `radii` 与渐变 `shade` 绘制圆角渐变矩形，裁剪于 `clip`。
    pub(crate) fn shade_rect(
        &mut self,
        area: IRect,
        radii: [f32; 4],
        shade: Shade<'_>,
        clip: IRect,
    ) {
        let Some(v) = self.visible(area, clip) else {
            return;
        };
        let radii = fit_area(radii, area);
        let round = radii.iter().any(|&r| r > 0.5);
        let r_max = widest(radii);
        let (stride, threads) = (self.stride, self.threads);
        let work = v.pixels() * BLEND_COST;
        parallel::bands(
            self.lines(v.y0, v.y1),
            stride,
            threads,
            work,
            |first, band| {
                for (i, line) in band.chunks_mut(stride).enumerate() {
                    let y = v.y0 + (first + i) as i32;
                    let py = y as f32 + 0.5;
                    let (solid0, solid1) =
                        if !round || (y >= area.y0 + r_max && y < area.y1 - r_max) {
                            (i32::MIN, i32::MAX)
                        } else {
                            (area.x0 + r_max, area.x1 - r_max)
                        };
                    for x in v.x0..v.x1 {
                        let cov = if round && (x < solid0 || x >= solid1) {
                            let px = x as f32 + 0.5;
                            let d = rounded_distance(area, radii, px, py);
                            ((0.5 - d).clamp(0.0, 1.0) * 255.0) as u32
                        } else {
                            255
                        };
                        if cov > 0 {
                            let p = &mut line[x as usize];
                            let color = shade.at(x, y);
                            *p = blend(*p, color, cov);
                        }
                    }
                }
            },
        );
    }

    /// 按 8 位覆盖率蒙版 `data`（尺寸与 `area` 相同）将渐变 `shade` 混合到画布上。
    pub(crate) fn shade_coverage(
        &mut self,
        area: IRect,
        data: &[u8],
        shade: Shade<'_>,
        clip: IRect,
    ) {
        let Some(v) = self.visible(area, clip) else {
            return;
        };
        let (w, cols) = (area.width(), v.width());
        for y in v.y0..v.y1 {
            let src = (y - area.y0) as usize * w + (v.x0 - area.x0) as usize;
            let row = self.row(y, v).iter_mut().zip(&data[src..src + cols]);
            for (x, (p, &m)) in (v.x0..).zip(row) {
                if m > 0 {
                    let color = shade.at(x, y);
                    *p = blend(*p, color, u32::from(m));
                }
            }
        }
    }
}
