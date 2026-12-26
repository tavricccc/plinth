//! 级联子菜单走廊保护（[`SafePolygon`]）。

use dayleaf_render::Rect;

/// 级联子菜单斜向移动保护走廊（三角安全区，对应 Ariakit / Base UI `SafePolygon`）。
///
/// 记录触发点 `origin` 向展开的子菜单卡片 `target` 张开的三角形保护区：鼠标从触发行向子菜单
/// 斜向移动经过父菜单其它行时不会意外收起子菜单；而一旦垂直向下/向上移出该走廊则立即退出保护。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SafePolygon {
    /// 鼠标在父级触发行上的离开锚点坐标。
    pub origin: (f32, f32),
    /// 展开的目标子菜单矩形。
    pub target: Rect,
    /// 在目标子菜单边缘额外放宽的像素容差。
    pub buffer: f32,
}

impl SafePolygon {
    /// 创建一个从 `origin` 指向 `target` 的安全三角走廊。
    pub const fn new(origin: (f32, f32), target: Rect, buffer: f32) -> Self {
        Self {
            origin,
            target,
            buffer,
        }
    }

    /// 判断当前指针坐标 `point` 是否仍处于向 `target` 移动的安全走廊或目标卡片自身范围内。
    pub fn contains(&self, point: (f32, f32)) -> bool {
        if self.target.w <= 0.0
            || self.target.h <= 0.0
            || !point.0.is_finite()
            || !point.1.is_finite()
        {
            return false;
        }
        let buf = self.buffer.max(0.0);
        if self.target.inset(-buf, -buf).contains(point.0, point.1) {
            return true;
        }

        let (ox, oy) = self.origin;
        let t = self.target;
        let (b, c) = if ox < t.x {
            if point.0 <= ox {
                return false;
            }
            ((t.x, t.y - buf), (t.x, t.bottom() + buf))
        } else if ox > t.right() {
            if point.0 >= ox {
                return false;
            }
            ((t.right(), t.y - buf), (t.right(), t.bottom() + buf))
        } else if oy < t.y {
            if point.1 <= oy {
                return false;
            }
            ((t.x - buf, t.y), (t.right() + buf, t.y))
        } else if oy > t.bottom() {
            if point.1 >= oy {
                return false;
            }
            ((t.x - buf, t.bottom()), (t.right() + buf, t.bottom()))
        } else {
            return false;
        };

        point_in_triangle(point, (ox, oy), b, c)
    }
}

fn point_in_triangle(p: (f32, f32), a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let cross = |p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)| -> f32 {
        (p1.0 - p3.0) * (p2.1 - p3.1) - (p2.0 - p3.0) * (p1.1 - p3.1)
    };
    let d1 = cross(p, a, b);
    let d2 = cross(p, b, c);
    let d3 = cross(p, c, a);
    let eps = 1e-3;
    let has_neg = d1 < -eps || d2 < -eps || d3 < -eps;
    let has_pos = d1 > eps || d2 > eps || d3 > eps;
    !(has_neg && has_pos)
}
