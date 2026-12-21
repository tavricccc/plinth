//! User-selectable accent hues and WCAG-derived accent colors.
//!
//! Matches the exact derivation rules of `ios/Plinth/Core/Hue.swift` so iOS and
//! desktop produce identical colors for all 10 hues across light and dark modes.

use crate::{Rgba, contrast, mix};

/// The 10 colors to choose from, for both folders and the interface accent.
///
/// The numeric `u8` discriminants are persisted in config/settings and shared
/// with iOS (`Hue.swift`); do not renumber them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum Hue {
    /// Blue (`#2B7FFE`), the default accent hue.
    #[default]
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
}

impl Hue {
    /// Display order in settings and folder color pickers (5 columns × 2 rows).
    pub const ALL: [Hue; 10] = [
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
            _ => None,
        }
    }

    /// Base saturated RGB color of this hue.
    pub const fn color(self) -> Rgba {
        match self {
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

    /// Small folder symbol color in lists and sidebars.
    pub const fn symbol_color(self, text: Rgba) -> Rgba {
        if matches!(self, Self::Gray) {
            text
        } else {
            self.color()
        }
    }

    /// Derived accent color set for light (`dark = false`) or dark (`dark = true`) mode.
    pub fn accent(self, dark: bool) -> Accent {
        Accent::of(self, dark)
    }
}

/// Colors derived from a [`Hue`] to communicate state (selection, checked boxes, caret, current tab).
///
/// Ordinary clickable controls stay monochrome ink (`text` / `on_text`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Accent {
    /// Checked boxes, caret, selection dots, and hue swatch fill.
    pub fill: Rgba,
    /// Checkmark / foreground drawn on top of `fill`.
    pub on_fill: Rgba,
    /// Subtle tinted background behind selected items.
    pub soft: Rgba,
    /// High-contrast foreground text/icon drawn on `soft` (WCAG contrast >= 6.2).
    pub text: Rgba,
}

impl Accent {
    /// Compute the accent palette for `hue` in light or dark mode.
    pub fn of(hue: Hue, dark: bool) -> Self {
        let surface = if dark {
            Rgba::hex(0x2B2B2B)
        } else {
            Rgba::hex(0xFFFFFF)
        };
        let contrary = if dark {
            Rgba::hex(0xFFFFFF)
        } else {
            Rgba::hex(0x000000)
        };
        let fill = mixed_until(hue.color(), contrary, if dark { 2.6 } else { 1.8 }, surface);
        let on_fill = if contrast(Rgba::hex(0xFFFFFF), fill) > 2.2 {
            Rgba::hex(0xFFFFFF)
        } else {
            Rgba::hex(0x1A1B1D)
        };
        let soft = mix(fill, surface, if dark { 0.24 } else { 0.11 });
        let text = mixed_until(hue.color(), contrary, 6.2, soft);
        Self {
            fill,
            on_fill,
            soft,
            text,
        }
    }
}

/// Mix `base` toward `other` in 4% sRGB steps (`0.00, 0.04, ..., 1.00`) until WCAG contrast
/// against `surface` reaches `goal`.
fn mixed_until(base: Rgba, other: Rgba, goal: f32, surface: Rgba) -> Rgba {
    for step in 0..=25 {
        let amount = step as f32 * 0.04;
        let candidate = mix(other, base, amount);
        if contrast(candidate, surface) >= goal {
            return candidate;
        }
    }
    other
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
        assert_eq!(Hue::from_id(10), None);
    }

    #[test]
    fn derived_accent_table_matches_ios_hue_swift() {
        // Exact values calculated from ios/Plinth/Core/Hue.swift (docs/windows-redesign-plan.md §4.1).
        let expected: [(Hue, [&str; 4], [&str; 4]); 10] = [
            (
                Hue::Blue,
                ["#2B7FFE", "#FFFFFF", "#E8F1FF", "#1C51A3"],
                ["#2B7FFE", "#FFFFFF", "#2B3F5E", "#AACCFF"],
            ),
            (
                Hue::Cyan,
                ["#0091B8", "#FFFFFF", "#E3F3F7", "#005D76"],
                ["#0091B8", "#FFFFFF", "#21434D", "#99D3E3"],
            ),
            (
                Hue::Teal,
                ["#009589", "#FFFFFF", "#E3F3F2", "#005F58"],
                ["#009589", "#FFFFFF", "#214442", "#99D5D0"],
            ),
            (
                Hue::Green,
                ["#019866", "#FFFFFF", "#E3F4EE", "#016141"],
                ["#019866", "#FFFFFF", "#214539", "#99D6C2"],
            ),
            (
                Hue::Yellow,
                ["#F0B001", "#1A1B1D", "#FDF6E3", "#735400"],
                ["#F0B001", "#1A1B1D", "#5A4B21", "#F8DC8F"],
            ),
            (
                Hue::Orange,
                ["#FF6801", "#FFFFFF", "#FFEEE3", "#8F3A01"],
                ["#FF6801", "#FFFFFF", "#5E3A21", "#FFC399"],
            ),
            (
                Hue::Pink,
                ["#F63299", "#FFFFFF", "#FEE8F4", "#9D2062"],
                ["#F63299", "#FFFFFF", "#5C2D45", "#FBADD6"],
            ),
            (
                Hue::Magenta,
                ["#8A0094", "#FFFFFF", "#F2E3F3", "#8A0094"],
                ["#A63DAE", "#FFFFFF", "#492F4A", "#DEB8E1"],
            ),
            (
                Hue::Purple,
                ["#7007E7", "#FFFFFF", "#EFE4FC", "#6C07DE"],
                ["#8D39EC", "#FFFFFF", "#422E59", "#D1B0F7"],
            ),
            (
                Hue::Gray,
                ["#52525C", "#FFFFFF", "#ECECED", "#52525C"],
                ["#6E6E76", "#FFFFFF", "#3B3B3D", "#C1C1C4"],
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
                    contrast(a.text, a.soft) >= 6.2,
                    "hue={hue:?} dark={dark} contrast(text, soft) = {}",
                    contrast(a.text, a.soft)
                );
            }
        }
    }
}
