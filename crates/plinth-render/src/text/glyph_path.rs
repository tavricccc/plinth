//! 字形轮廓：`skrifa` 读出的点和命令，按 `zeno` 的格式存放。

use zeno::{Point, Verb};

/// 一个字形的轮廓：点和绘制命令分开存放，与 `zeno` 的轮廓格式相同。
#[derive(Debug, Default, Clone)]
pub(crate) struct GlyphPath {
    /// 各命令用到的点，依次排列。
    pub points: Vec<Point>,
    /// 绘制命令。
    pub verbs: Vec<Verb>,
}

impl GlyphPath {
    /// 返回 `zeno` 能直接使用的路径数据。
    pub(crate) fn data(&self) -> (&[Point], &[Verb]) {
        (&self.points, &self.verbs)
    }
}

impl skrifa::PathSink for GlyphPath {
    fn move_to(&mut self, x: f32, y: f32) {
        self.points.push(Point::new(x, y));
        self.verbs.push(Verb::MoveTo);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.points.push(Point::new(x, y));
        self.verbs.push(Verb::LineTo);
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.points.extend([Point::new(cx, cy), Point::new(x, y)]);
        self.verbs.push(Verb::QuadTo);
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.points
            .extend([Point::new(cx0, cy0), Point::new(cx1, cy1), Point::new(x, y)]);
        self.verbs.push(Verb::CurveTo);
    }

    fn close(&mut self) {
        self.verbs.push(Verb::Close);
    }
}
