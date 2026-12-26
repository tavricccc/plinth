//! 文字边缘的平滑方式：灰度，或利用液晶屏每个像素的红、绿、蓝三条子像素。

/// 缩放达到该倍数时改用灰度：像素已足够细，子像素只增加开销和彩边。
const DENSE_SCALE: f32 = 2.0;

/// 字形边缘的平滑方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Smoothing {
    /// 每个像素一个覆盖率。
    #[default]
    Grey,
    /// 每个像素的三条子像素各有一个覆盖率，从左到右为红、绿、蓝。
    Rgb,
    /// 同 [`Self::Rgb`]，从左到右为蓝、绿、红。
    Bgr,
}

impl Smoothing {
    /// Windows 的「调整 `ClearType` 文本」设置；关闭时为灰度。
    #[allow(unsafe_code)] // SystemParametersInfoW
    pub(crate) fn system() -> Self {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            FE_FONTSMOOTHINGCLEARTYPE, FE_FONTSMOOTHINGORIENTATIONBGR, SPI_GETFONTSMOOTHING,
            SPI_GETFONTSMOOTHINGORIENTATION, SPI_GETFONTSMOOTHINGTYPE, SystemParametersInfoW,
        };
        let read = |action| {
            let mut value = 0u32;
            // SAFETY: 这三项设置向 `pvparam` 指向的位置写入一个 `u32`，`value` 在调用期间有效。
            let ok = unsafe { SystemParametersInfoW(action, 0, (&raw mut value).cast(), 0) };
            (ok != 0).then_some(value)
        };
        if read(SPI_GETFONTSMOOTHING).unwrap_or(0) == 0
            || read(SPI_GETFONTSMOOTHINGTYPE) != Some(FE_FONTSMOOTHINGCLEARTYPE)
        {
            return Self::Grey;
        }
        match read(SPI_GETFONTSMOOTHINGORIENTATION) {
            Some(FE_FONTSMOOTHINGORIENTATIONBGR) => Self::Bgr,
            _ => Self::Rgb,
        }
    }

    /// 缩放为 `scale` 倍时实际使用的方式。
    pub(crate) fn at_scale(self, scale: f32) -> Self {
        if scale >= DENSE_SCALE {
            Self::Grey
        } else {
            self
        }
    }
}
