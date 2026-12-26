//! Ported from Quiet MD (`folder_card.rs`, `sidebar_drag.rs`, revision 2450b5b6).
//! Copyright (c) 2026 s1dashu, MIT; see the repository NOTICE.

use dayleaf_render::Corners;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{Attachments, Card};
use crate::app::animation::spring::Spring;
use crate::app::animation::{
    Clock, LIBRARY_ENTER_ANIMATION, LIBRARY_EXIT_ANIMATION, LIBRARY_SWITCH_ANIMATION, stage,
};

/// The cards that are on their way to another place, by path.
#[derive(Default)]
pub(super) struct CardMotion {
    offsets: HashMap<PathBuf, (Spring<2>, Instant)>,
    moving: bool,
}

impl CardMotion {
    pub(super) fn update(&mut self, enabled: bool, now: Instant) {
        self.moving = false;
        if !enabled {
            self.offsets.clear();
            return;
        }
        self.offsets.retain(|_, (spring, last)| {
            let dt = now
                .saturating_duration_since(*last)
                .as_secs_f32()
                .min(0.032);
            *last = now;
            let moving = spring.step(dt);
            self.moving |= moving;
            moving || spring.target != [0.0, 0.0]
        });
    }

    pub(super) fn offset(&self, path: &Path) -> [f32; 2] {
        self.offsets.get(path).map_or([0.0, 0.0], |(s, _)| s.p)
    }

    pub(super) fn aim(&mut self, path: &Path, target: [f32; 2], animate: bool, now: Instant) {
        if target == [0.0, 0.0] && !self.offsets.contains_key(path) {
            return;
        }
        let (spring, _) = self
            .offsets
            .entry(path.to_path_buf())
            .or_insert_with(|| (Spring::new([0.0, 0.0]), now));
        spring.target = target;
        if !animate {
            spring.snap();
        } else if spring.p != spring.target || spring.v != [0.0, 0.0] {
            self.moving = true;
        }
    }

    /// Let a card glide to its place from `from`.
    pub(super) fn glide(&mut self, path: PathBuf, from: [f32; 2], now: Instant) {
        let spring = Spring::from_to(from, [0.0, 0.0]);
        self.offsets.insert(path, (spring, now));
        self.moving = true;
    }

    pub(super) fn clear(&mut self) {
        self.offsets.clear();
    }

    pub(super) fn moving(&self) -> bool {
        self.moving
    }
}

/// 笔记库目录切换的空间方向，决定焦点缩放、圆角收敛与卡片涌现轨迹。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NavDirection {
    /// 深入子目录：旧网格绕被点击文件夹放大淡出，新卡片自该方向舒展落位。
    Enter,
    /// 返回上级目录或主页：当前子目录缩小并收圆角回落至父目录对应文件夹处。
    Exit,
    /// 同级目录切换或从文档切入目录：轻柔交叉淡入上浮。
    Switch,
}

impl NavDirection {
    pub(crate) fn between(old: Option<&Path>, new: &Path) -> Self {
        match old {
            Some(old) if new.starts_with(old) && new != old => Self::Enter,
            Some(old) if old.starts_with(new) && old != new => Self::Exit,
            _ => Self::Switch,
        }
    }

    pub(crate) fn duration(self) -> Duration {
        match self {
            Self::Enter => LIBRARY_ENTER_ANIMATION,
            Self::Exit => LIBRARY_EXIT_ANIMATION,
            Self::Switch => LIBRARY_SWITCH_ANIMATION,
        }
    }
}

/// 切换瞬间暂存的旧目录视图状态：在首帧截取像素快照后立即释放，平时零拷贝开销。
pub(crate) struct OutgoingLibrary {
    pub(crate) folder: Option<PathBuf>,
    pub(crate) cards: Vec<Card>,
    pub(crate) attachments: Attachments,
    pub(crate) scroll: f32,
    pub(crate) error: Option<String>,
}

/// 过渡期间旧画面的生命周期。
pub(crate) enum OutgoingLayer {
    /// 首帧待绘制并截取快照的旧目录数据。
    Pending(Box<OutgoingLibrary>),
    /// 已截取的旧目录像素快照，后续各帧直接多线程 SIMD 缩放叠加。
    Captured(dayleaf_render::Snapshot),
    /// 无旧目录画面（例如从笔记文档进入目录）。
    None,
}

/// 过渡期间新目录画面的快照缓存，避免动画每帧重复排版折行与重绘所有卡片。
pub(crate) enum IncomingLayer {
    /// 尚未截取，或目录卡片/摘要刚有更新需要刷新一次快照。
    Dirty,
    /// 已截取的新目录像素快照（无悬停高亮框）及其对应的滚动位置。
    Captured {
        snap: dayleaf_render::Snapshot,
        scroll: f32,
    },
}

/// 单个快照图层在当前帧的变换与淡入淡出参数。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LayerTransform {
    pub(crate) pivot: (f32, f32),
    pub(crate) offset: (f32, f32),
    pub(crate) scale: f32,
    pub(crate) radius: Corners,
    pub(crate) opacity: f32,
}

/// 过渡动画时钟：先短暂等待首屏目录摘要就绪再正式起表，杜绝首帧跳过数十毫秒的卡顿感。
enum TransitionClock {
    Waiting { since: Instant, duration: Duration },
    Running(Clock),
}

/// 最多等待本地目录首批真实摘要的时长；超时后立刻起表展示骨架淡入，避免慢盘阻塞。
const READY_WAIT_CAP: Duration = Duration::from_millis(50);

/// 笔记库进入/退出/切换文件夹的双快照焦点缩放过渡状态。
pub(crate) struct FolderTransition {
    pub(crate) direction: NavDirection,
    clock: TransitionClock,
    /// 焦点锚点（窗口逻辑坐标）：`Enter` 为被点文件夹中心，`Exit` 在父目录就绪后解析。
    pub(crate) origin: Option<(f32, f32)>,
    /// 离开的目录路径，供 `Exit` 在父目录卡片网格中定位对应的目标文件夹卡片。
    pub(crate) from_folder: Option<PathBuf>,
    pub(crate) outgoing: OutgoingLayer,
    pub(crate) incoming: IncomingLayer,
}

fn ease_out_cubic(t: f32) -> f32 {
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

/// 临界阻尼弹簧曲线（无超调、起步 C1 柔和、收尾轻盈）：`1 - (1 + ωt) e^(-ωt)` 并归一化到 `[0, 1]`。
fn spring_curve(t: f32, omega: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let end = 1.0 - (1.0 + omega) * (-omega).exp();
    ((1.0 - (1.0 + omega * t) * (-omega * t).exp()) / end).clamp(0.0, 1.0)
}

impl FolderTransition {
    pub(crate) fn for_page(
        clock: Clock,
        direction: NavDirection,
        origin: Option<(f32, f32)>,
        outgoing: OutgoingLayer,
    ) -> Self {
        Self {
            clock: TransitionClock::Running(clock),
            ..Self::new_waiting(direction, origin, None, outgoing)
        }
    }

    pub(crate) fn new_waiting(
        direction: NavDirection,
        origin: Option<(f32, f32)>,
        from_folder: Option<PathBuf>,
        outgoing: OutgoingLayer,
    ) -> Self {
        Self {
            direction,
            clock: TransitionClock::Waiting {
                since: Instant::now(),
                duration: direction.duration(),
            },
            origin,
            from_folder,
            outgoing,
            incoming: IncomingLayer::Dirty,
        }
    }

    pub(crate) fn is_waiting(&self) -> bool {
        matches!(self.clock, TransitionClock::Waiting { .. })
    }

    pub(crate) fn wait_expired(&self) -> bool {
        match self.clock {
            TransitionClock::Waiting { since, .. } => since.elapsed() >= READY_WAIT_CAP,
            TransitionClock::Running(_) => true,
        }
    }

    /// 首批真实卡片就绪（或超过等待上限）时正式启动动画时钟，使第一动画帧严格从 `t = 0` 起步。
    pub(crate) fn start_now(&mut self) {
        if let TransitionClock::Waiting { duration, .. } = self.clock {
            self.clock = TransitionClock::Running(Clock::new(duration));
        }
    }

    /// 目录卡片或批次摘要更新时标记新快照脏，下帧重捕一次真实内容。
    pub(crate) fn invalidate_incoming(&mut self) {
        self.incoming = IncomingLayer::Dirty;
    }

    pub(crate) fn done(&self) -> bool {
        match self.clock {
            TransitionClock::Waiting { .. } => false,
            TransitionClock::Running(clock) => clock.done(),
        }
    }

    fn linear(&self) -> f32 {
        match self.clock {
            TransitionClock::Waiting { .. } => 0.0,
            TransitionClock::Running(clock) => clock.linear(),
        }
    }

    fn has_outgoing(&self) -> bool {
        !matches!(self.outgoing, OutgoingLayer::None)
    }

    /// 旧目录快照在当前帧的变换；在前 36% 利落淡出，避免与新目录正文双影糊成一片。
    pub(crate) fn outgoing_style(&self, anchor: (f32, f32)) -> Option<LayerTransform> {
        let t = self.linear();
        let fade_end = 0.36;
        if t >= fade_end {
            return None;
        }
        let u = (t / fade_end).clamp(0.0, 1.0);
        let ease = ease_out_cubic(u);
        let opacity = 1.0 - stage(t, 0.0, fade_end);
        let (scale, offset, radius) = match self.direction {
            NavDirection::Enter => (1.0 + 0.14 * ease, (0.0, 0.0), 0.0),
            NavDirection::Exit => (1.0 - 0.12 * ease, (0.0, 0.0), 18.0 * ease),
            NavDirection::Switch => (1.0 - 0.03 * ease, (0.0, -10.0 * ease), 0.0),
        };
        Some(LayerTransform {
            pivot: anchor,
            offset,
            scale,
            radius: Corners::all(radius),
            opacity,
        })
    }

    /// 新目录快照在当前帧的变换：与旧画面保持同向镜头纵深动势，借助临界阻尼弹簧丝滑减速落位。
    pub(crate) fn incoming_style(&self, anchor: (f32, f32)) -> Option<LayerTransform> {
        let t = self.linear();
        let opacity = if self.has_outgoing() {
            stage(t, 0.10, 0.44)
        } else {
            stage(t, 0.0, 0.40)
        };
        if opacity <= 0.005 {
            return None;
        }
        let s = spring_curve(t, 7.5);
        let (scale, offset, radius) = match self.direction {
            NavDirection::Enter => (0.90 + 0.10 * s, (0.0, 0.0), 16.0 * (1.0 - s)),
            NavDirection::Exit => (1.09 - 0.09 * s, (0.0, 0.0), 0.0),
            NavDirection::Switch => (0.96 + 0.04 * s, (0.0, 14.0 * (1.0 - s)), 10.0 * (1.0 - s)),
        };
        Some(LayerTransform {
            pivot: anchor,
            offset,
            scale,
            radius: Corners::all(radius),
            opacity,
        })
    }
}
