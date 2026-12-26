//! 读取当前用户的注册表（`HKEY_CURRENT_USER`）。

#![allow(unsafe_code)]

use std::ffi::c_void;

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_ROUTINE_FLAGS, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
};

/// 读字符串值；值不存在或不是字符串时为 `None`。
pub fn user_string(key: &str, name: &str) -> Option<String> {
    let mut bytes = 0;
    get(key, name, RRF_RT_REG_SZ, std::ptr::null_mut(), &mut bytes)?;
    let mut text = vec![0u16; (bytes as usize).div_ceil(2)];
    get(
        key,
        name,
        RRF_RT_REG_SZ,
        text.as_mut_ptr().cast(),
        &mut bytes,
    )?;
    let end = text.iter().position(|&unit| unit == 0)?;
    Some(String::from_utf16_lossy(&text[..end]))
}

/// 读 32 位整数值；值不存在或不是整数时为 `None`。
pub fn user_dword(key: &str, name: &str) -> Option<u32> {
    let mut value = 0u32;
    let mut bytes = size_of::<u32>() as u32;
    let out = (&raw mut value).cast();
    get(key, name, RRF_RT_REG_DWORD, out, &mut bytes)?;
    Some(value)
}

/// `bytes` 是 `out` 能写的字节数，返回后是值的字节数；`out` 为空时只取大小。
fn get(
    key: &str,
    name: &str,
    kind: REG_ROUTINE_FLAGS,
    out: *mut c_void,
    bytes: &mut u32,
) -> Option<()> {
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<_>>();
    let (key, name) = (wide(key), wide(name));
    let no_type = std::ptr::null_mut();
    // SAFETY: 两个名字以 NUL 结尾；`out` 为空或指向 `bytes` 个可写字节。
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            kind,
            no_type,
            out,
            bytes,
        )
    };
    (status == ERROR_SUCCESS).then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_read_by_type() {
        // 每个 Windows 用户都有这一项。
        assert!(user_string("Environment", "TEMP").is_none_or(|text| !text.is_empty()));
        let desktop = r"Control Panel\Desktop";
        let delay = user_string(desktop, "MenuShowDelay").expect("a string value");
        assert!(delay.parse::<u32>().is_ok(), "{delay:?}");
        assert_eq!(user_dword(desktop, "MenuShowDelay"), None);
        assert_eq!(user_string(desktop, "dayleaf-missing"), None);
        let dwm = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
        assert!(user_dword(dwm, "ProxyEnable").is_some());
    }
}
