//! User-selectable accent hues and WCAG-derived accent colors.
//!
//! `ios/Dayleaf/Core/Hue.swift` mirrors [`Accent::of`], so iOS and desktop produce
//! identical colors for every hue in light and dark. The same percentages are in
//! `cloud/dayleaf-sync-worker/public/css/tokens.css`.

use crate::{PaperTokens, Rgba, contrast};

/// The colors to choose from, for both folders and the interface accent.
///
/// The numeric `u8` discriminants are persisted in config/settings and shared
/// with iOS (`Hue.swift`); do not renumber them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum Hue {
    /// Blue (`#2B7FFE`).
    Blue = 0,
    /// Orange (`#FF6801`).
    Orange = 1,
    /// Green (`#019866`).
    Green = 2,
    /// Purple (`#7007E7`).
    Purple = 3,
    /// Pink (`#F63299`).
    Pink = 4,
    /// Yellow (`#F0B001`).
    Yellow = 5,
    /// Teal (`#009589`).
    Teal = 6,
    /// Magenta (`#8A0094`).
    Magenta = 7,
    /// Gray (`#52525C`), the default folder color.
    Gray = 8,
    /// Cyan (`#0091B8`).
    Cyan = 9,
    /// Leaf green (`#4F8A63`), the default accent hue.
    #[default]
    Leaf = 10,
}

impl Hue {
    /// Display order in settings, the default first.
    pub const ALL: [Hue; 11] = [
        Hue::Leaf,
        Hue::Blue,
        Hue::Cyan,
        Hue::Teal,
        Hue::Green,
        Hue::Yellow,
        Hue::Orange,
        Hue::Pink,
        Hue::Magenta,
        Hue::Purple,
        Hue::Gray,
    ];

    /// Stored numeric identifier matching iOS `Hue.rawValue`.
    pub const fn id(self) -> u8 {
        self as u8
    }

    /// Decode a stored numeric identifier.
    pub const fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Self::Blue),
            1 => Some(Self::Orange),
            2 => Some(Self::Green),
            3 => Some(Self::Purple),
            4 => Some(Self::Pink),
            5 => Some(Self::Yellow),
            6 => Some(Self::Teal),
            7 => Some(Self::Magenta),
            8 => Some(Self::Gray),
            9 => Some(Self::Cyan),
            10 => Some(Self::Leaf),
            _ => None,
        }
    }

    /// Base saturated RGB color of this hue.
    pub const fn color(self) -> Rgba {
        match self {
            Self::Leaf => Rgba::hex(0x4F8A63),
            Self::Blue => Rgba::hex(0x2B7FFE),
            Self::Cyan => Rgba::hex(0x0091B8),
            Self::Teal => Rgba::hex(0x009589),
            Self::Green => Rgba::hex(0x019866),
            Self::Yellow => Rgba::hex(0xF0B001),
            Self::Orange => Rgba::hex(0xFF6801),
            Self::Pink => Rgba::hex(0xF63299),
            Self::Magenta => Rgba::hex(0x8A0094),
            Self::Purple => Rgba::hex(0x7007E7),
            Self::Gray => Rgba::hex(0x52525C),
        }
    }

    /// Traditional Chinese (Taiwan) display name.
    pub const fn name_zh_tw(self) -> &'static str {
        match self {
            Self::Leaf => "葉綠",
            Self::Blue => "藍色",
            Self::Cyan => "湖藍色",
            Self::Teal => "青綠色",
            Self::Green => "綠色",
            Self::Yellow => "黃色",
            Self::Orange => "橘色",
            Self::Pink => "桃紅色",
            Self::Magenta => "紫紅色",
            Self::Purple => "紫色",
            Self::Gray => "灰色",
        }
    }

    /// Folder card body color: gray folders stay paper-neutral; colored folders use the hue.
    pub const fn folder_color(self, dark: bool) -> Rgba {
        if matches!(self, Self::Gray) {
            if dark {
                Rgba::hex(0x454545)
            } else {
                Rgba::hex(0xFAFAFA)
            }
        } else {
            self.color()
        }
    }

    /// Derived accent color set for light (`dark = false`) or dark (`dark = true`) mode.
    pub fn accent(self, dark: bool) -> Accent {
        Accent::of(self, dark)
    }
}

/// Colors derived from a [`Hue`]: what is chosen, done or current, and the main button.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Accent {
    /// Checked boxes, caret, the shown day and the main button.
    pub fill: Rgba,
    /// Text and check marks on `fill`: always the paper.
    pub on_fill: Rgba,
    /// Behind a chosen item, a written day or a chip.
    pub soft: Rgba,
    /// Text and icons on `soft`, and links.
    pub text: Rgba,
}

/// Lowest contrast of [`Accent::on_fill`] on [`Accent::fill`].
const ON_FILL_CONTRAST: f32 = 4.5;
/// Lowest contrast of [`Accent::text`] on [`Accent::soft`].
const TEXT_CONTRAST: f32 = 6.2;

impl Accent {
    /// The accent colors of `hue`. All mixing happens in Oklab:
    ///
    /// | | light | dark |
    /// | --- | --- | --- |
    /// | `fill` | 88% hue + black | 80% hue + white |
    /// | `on_fill` | paper `#FCFDFB` | paper `#1F2521` |
    /// | `soft` | 15% hue + paper | 26% hue + paper |
    /// | `text` | 62% hue + `#0C140E` | 42% hue + white |
    ///
    /// `fill` and `text` are read, or read upon. While they miss their contrast, the share of the
    /// hue drops by 4 percentage points at a time.
    pub fn of(hue: Hue, dark: bool) -> Self {
        let hue = hue.color();
        let paper = PaperTokens::for_dark(dark).editor_bg;
        let white = Rgba::hex(0xFFFFFF);
        let (fill, soft, text) = if dark {
            ((0.80, white), 0.26, (0.42, white))
        } else {
            (
                (0.88, Rgba::hex(0x000000)),
                0.15,
                (0.62, Rgba::hex(0x0C140E)),
            )
        };
        let soft = mix_oklab(hue, paper, soft);
        Self {
            fill: mixed_until(hue, fill, ON_FILL_CONTRAST, paper),
            on_fill: paper,
            soft,
            text: mixed_until(hue, text, TEXT_CONTRAST, soft),
        }
    }
}

/// `share` of `hue` mixed with `other`, then 4 percentage points less of `hue` at a time until the
/// contrast against `surface` reaches `goal`.
fn mixed_until(hue: Rgba, (share, other): (f32, Rgba), goal: f32, surface: Rgba) -> Rgba {
    (0..=25)
        .map(|step| mix_oklab(hue, other, (share - step as f32 * 0.04).max(0.0)))
        .find(|&candidate| contrast(candidate, surface) >= goal)
        .unwrap_or(other)
}

/// CSS `color-mix(in oklab, a share, b)` of two opaque colors.
pub fn mix_oklab(a: Rgba, b: Rgba, share: f32) -> Rgba {
    let (a, b) = (to_oklab(a), to_oklab(b));
    from_oklab(std::array::from_fn(|i| b[i] + (a[i] - b[i]) * share))
}

fn to_oklab(c: Rgba) -> [f32; 3] {
    let [r, g, b] = [c.r, c.g, c.b].map(|v| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn from_oklab([l, a, b]: [f32; 3]) -> Rgba {
    let cube = |v: f32| v * v * v;
    let long = cube(l + 0.396_337_78 * a + 0.215_803_76 * b);
    let medium = cube(l - 0.105_561_346 * a - 0.063_854_17 * b);
    let short = cube(l - 0.089_484_18 * a - 1.291_485_5 * b);
    let [r, g, b] = [
        4.076_741_7 * long - 3.307_711_6 * medium + 0.230_969_94 * short,
        -1.268_438 * long + 2.609_757_4 * medium - 0.341_319_38 * short,
        -0.004_196_086_3 * long - 0.703_418_6 * medium + 1.707_614_7 * short,
    ]
    .map(|v| {
        let v = if v <= 0.003_130_8 {
            v * 12.92
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        };
        v.clamp(0.0, 1.0)
    });
    Rgba { r, g, b, a: 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format_hex_rgb;

    #[test]
    fn hue_ids_roundtrip() {
        for hue in Hue::ALL {
            assert_eq!(Hue::from_id(hue.id()), Some(hue));
        }
        assert_eq!(Hue::from_id(11), None);
        assert_eq!(Hue::default(), Hue::ALL[0]);
        assert_eq!(Hue::default().id(), 10);
    }

    #[test]
    fn derived_accent_table_matches_ios_hue_swift() {
        // ios/Dayleaf/Core/Hue.swift has to give the same values.
        let expected: [(Hue, [&str; 4], [&str; 4]); 11] = [
            (
                Hue::Leaf,
                ["#417452", "#FCFDFB", "#E1EBE3", "#345940"],
                ["#72A180", "#1F2521", "#2C3D31", "#B4CDBB"],
            ),
            (
                Hue::Blue,
                ["#236AD6", "#FCFDFB", "#DDEBFE", "#1E5190"],
                ["#5A9BFF", "#1F2521", "#253D55", "#A9CCFF"],
            ),
            (
                Hue::Cyan,
                ["#007A9B", "#FCFDFB", "#DEEDF1", "#16596A"],
                ["#54A7C7", "#1F2521", "#243F45", "#A8D1E2"],
            ),
            (
                Hue::Teal,
                ["#007D73", "#FCFDFB", "#DEEDE9", "#165A51"],
                ["#54AA9F", "#1F2521", "#24403A", "#A9D2CC"],
            ),
            (
                Hue::Green,
                ["#017F55", "#FCFDFB", "#DEEEE4", "#175C3E"],
                ["#54AD83", "#1F2521", "#244132", "#A9D4BC"],
            ),
            (
                Hue::Yellow,
                ["#8F6700", "#FCFDFB", "#FBF2DF", "#6B561D"],
                ["#F4C15C", "#1F2521", "#50462A", "#FADFAF"],
            ),
            (
                Hue::Orange,
                ["#BE4B01", "#FCFDFB", "#FFE9DD", "#87421A"],
                ["#FF8B53", "#1F2521", "#553926", "#FFC4A8"],
            ),
            (
                Hue::Pink,
                ["#D02980", "#FCFDFB", "#FFE3EC", "#8D2F59"],
                ["#FE69AD", "#1F2521", "#54313D", "#FFB4D3"],
            ),
            (
                Hue::Magenta,
                ["#74007C", "#FCFDFB", "#EDDBEC", "#581B5D"],
                ["#B770BC", "#1F2521", "#3B283D", "#D1A1D4"],
            ),
            (
                Hue::Purple,
                ["#5D05C3", "#FCFDFB", "#E3E0FC", "#46238D"],
                ["#9675F5", "#1F2521", "#312C51", "#BBACFC"],
            ),
            (
                Hue::Gray,
                ["#44444C", "#FCFDFB", "#E0E1E1", "#36393C"],
                ["#8C8C93", "#1F2521", "#2C302F", "#B2B2B7"],
            ),
        ];

        for (hue, light_exp, dark_exp) in expected {
            for (dark, exp) in [(false, light_exp), (true, dark_exp)] {
                let a = Accent::of(hue, dark);
                let got = [
                    format_hex_rgb(a.fill),
                    format_hex_rgb(a.on_fill),
                    format_hex_rgb(a.soft),
                    format_hex_rgb(a.text),
                ];
                assert_eq!(got, exp, "hue={hue:?} dark={dark}");
                assert!(
                    contrast(a.on_fill, a.fill) >= 4.5,
                    "hue={hue:?} dark={dark} contrast(on_fill, fill) = {}",
                    contrast(a.on_fill, a.fill)
                );
                assert!(
                    contrast(a.text, a.soft) >= 6.2,
                    "hue={hue:?} dark={dark} contrast(text, soft) = {}",
                    contrast(a.text, a.soft)
                );
            }
        }
    }
}
