//! 改动文件系统的操作：建目录、新建文件、改名、复制、删除。

#[cfg(test)]
mod tests;

#[cfg(target_arch = "wasm32")]
use std::io;
#[cfg(not(target_arch = "wasm32"))]
use std::io::{self, Write};
use std::path::Path;

/// 创建目录 `path`；上级目录必须已存在。
///
/// # Errors
///
/// 与 `std::fs::create_dir` 相同。
pub fn create_dir(path: impl AsRef<Path>) -> io::Result<()> {
    #[cfg(target_arch = "wasm32")]
    return crate::vfs::create_dir(path.as_ref());
    #[cfg(not(target_arch = "wasm32"))]
    return std::fs::create_dir(path);
}

/// 创建目录 `path` 及其不存在的各级上级目录；目录已存在时成功。
///
/// # Errors
///
/// 与 `std::fs::create_dir_all` 相同。
pub fn create_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
    #[cfg(target_arch = "wasm32")]
    return crate::vfs::create_dir_all(path.as_ref());
    #[cfg(not(target_arch = "wasm32"))]
    return std::fs::create_dir_all(path);
}

/// 新建文件 `path` 并写入 `contents`；`path` 上已有任何条目时不覆盖。
///
/// 写入失败时删除写了一部分的文件。
///
/// # Errors
///
/// `path` 已存在时返回 [`io::ErrorKind::AlreadyExists`]；其余与创建和写入文件相同。
pub fn create_new(path: impl AsRef<Path>, contents: &[u8]) -> io::Result<()> {
    #[cfg(target_arch = "wasm32")]
    return crate::vfs::create_new(path.as_ref(), contents);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let path = path.as_ref();
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        if let Err(error) = file.write_all(contents) {
            let _ = std::fs::remove_file(path);
            return Err(error);
        }
        Ok(())
    }
}

/// 把 `contents` 写入 `path`，文件已存在时覆盖全部内容。
///
/// 不经过临时文件，写入中途失败时文件只剩部分内容；文档的保存使用 [`save`](super::save)。
///
/// # Errors
///
/// 与 `std::fs::write` 相同。
pub fn write(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
    #[cfg(target_arch = "wasm32")]
    return crate::vfs::write(path.as_ref(), contents.as_ref());
    #[cfg(not(target_arch = "wasm32"))]
    return std::fs::write(path, contents);
}

/// 把 `from` 改名为 `to`。
///
/// # Errors
///
/// 与 `std::fs::rename` 相同。
pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    #[cfg(target_arch = "wasm32")]
    return crate::vfs::rename(from.as_ref(), to.as_ref(), true);
    #[cfg(not(target_arch = "wasm32"))]
    return std::fs::rename(from, to);
}

/// 移动文件、目录或链接。目标已存在时保留双方并返回错误，绝不退回可覆盖的改名。
///
/// # Errors
///
/// 目标已存在、跨卷、平台或文件系统不支持不覆盖的改名，或文件系统操作失败。
pub fn rename_no_replace(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    let (from, to) = (from.as_ref(), to.as_ref());
    #[cfg(target_arch = "wasm32")]
    return crate::vfs::rename(from, to, false);
    #[cfg(not(target_arch = "wasm32"))]
    return local_rename_no_replace(from, to);
}

#[cfg(any(target_vendor = "apple", target_os = "linux"))]
#[allow(unsafe_code)]
fn local_rename_no_replace(from: &Path, to: &Path) -> io::Result<()> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let from = CString::new(from.as_os_str().as_bytes())?;
    let to = CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: 两个以 NUL 结尾的字符串在调用期间有效。
    #[cfg(target_vendor = "apple")]
    let result = unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) };
    // SAFETY: 同上。
    #[cfg(target_os = "linux")]
    let result = unsafe {
        libc::syscall(
            libc::SYS_renameat2,
            libc::AT_FDCWD,
            from.as_ptr(),
            libc::AT_FDCWD,
            to.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn local_rename_no_replace(from: &Path, to: &Path) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    let (from, to) = (wide(from)?, wide(to)?);
    // SAFETY: 两段以 NUL 结尾的缓冲区在调用期间有效。不开启覆盖或跨卷复制。
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// 返回以 NUL 结尾的 UTF-16 路径；过长的路径加上 `\\?\` 前缀，与 `std::fs` 的处理相同。
#[cfg(windows)]
fn wide(path: &Path) -> io::Result<Vec<u16>> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStrExt;
    /// 目录路径的长度上限（`MAX_PATH` 减去 8.3 文件名），比文件的更短。
    const LONGEST: usize = 247;
    let absolute = std::path::absolute(path)?;
    let mut full: Vec<u16> = absolute.as_os_str().encode_wide().collect();
    if full.contains(&0) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let slash = u16::from(b'\\');
    if full.len() >= LONGEST && !full.starts_with(&[slash, slash, u16::from(b'?'), slash]) {
        let (prefix, skip) = if full.starts_with(&[slash, slash]) {
            (r"\\?\UNC\", 2)
        } else {
            (r"\\?\", 0)
        };
        let mut long: Vec<u16> = OsString::from(prefix).encode_wide().collect();
        long.extend_from_slice(&full[skip..]);
        full = long;
    }
    full.push(0);
    Ok(full)
}

#[cfg(not(any(
    windows,
    target_vendor = "apple",
    target_os = "linux",
    target_arch = "wasm32"
)))]
fn local_rename_no_replace(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

/// 把文件 `from` 的内容和权限复制到 `to`，返回复制的字节数；`to` 已存在时覆盖。
///
/// # Errors
///
/// 与 `std::fs::copy` 相同。
pub fn copy(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<u64> {
    copy_watched(from, to, &|_| true)
}

/// 同 [`copy`]，复制期间把新复制的字节数报告给 `watch`；`watch` 返回假时停止复制。
///
/// 开始之前报告一次（0 字节），完成之后报告一次。
///
/// # Errors
///
/// `watch` 返回假而停止时返回 [`io::ErrorKind::Interrupted`]，其余与 `std::fs::copy` 相同。
pub fn copy_watched(
    from: impl AsRef<Path>,
    to: impl AsRef<Path>,
    watch: &dyn Fn(u64) -> bool,
) -> io::Result<u64> {
    if !watch(0) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    #[cfg(target_arch = "wasm32")]
    let copied = crate::vfs::copy(from.as_ref(), to.as_ref())?;
    #[cfg(not(target_arch = "wasm32"))]
    let copied = std::fs::copy(from, to)?;
    watch(copied);
    Ok(copied)
}

/// 把 `path` 的权限位设为 `mode`（低 12 位）；本机是 Windows 时什么都不做。
///
/// # Errors
///
/// 与 `std::fs::set_permissions` 相同。
pub fn set_mode(path: impl AsRef<Path>, mode: u32) -> io::Result<()> {
    let (path, mode) = (path.as_ref(), mode & 0o7777);
    #[cfg(unix)]
    return std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(mode));
    #[cfg(not(unix))]
    {
        let _ = (path, mode);
        Ok(())
    }
}

/// 把符号链接 `from` 复制为指向同一目标的符号链接 `to`，不复制目标的内容。
///
/// Windows 上链接分为指向目录的和指向文件的两种，按 `from` 此刻指向的目标选择；创建符号链接
/// 需要相应的权限。
///
/// # Errors
///
/// 读取或创建链接失败时返回对应的 `io::Error`。
pub fn copy_symlink(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (from.as_ref(), to.as_ref());
        return Err(io::Error::from(io::ErrorKind::Unsupported));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (from, to) = (from.as_ref(), to.as_ref());
        let target = std::fs::read_link(from)?;
        #[cfg(unix)]
        return std::os::unix::fs::symlink(target, to);
        #[cfg(windows)]
        return if std::fs::metadata(from).is_ok_and(|m| m.is_dir()) {
            std::os::windows::fs::symlink_dir(target, to)
        } else {
            std::os::windows::fs::symlink_file(target, to)
        };
    }
}

/// 删除文件 `path`（符号链接删除链接本身）。
///
/// # Errors
///
/// 与 `std::fs::remove_file` 相同。
pub fn remove_file(path: impl AsRef<Path>) -> io::Result<()> {
    #[cfg(target_arch = "wasm32")]
    return crate::vfs::remove_file(path.as_ref());
    #[cfg(not(target_arch = "wasm32"))]
    return std::fs::remove_file(path);
}

/// 删除 `path`：文件和符号链接删除其本身，目录连同其中的全部内容一起删除。不可恢复。
///
/// # Errors
///
/// `path` 不存在，或其中有无法删除的项时返回对应的 `std::io::Error`；后一种情况下已删除的
/// 部分不恢复。
pub fn remove_all(path: impl AsRef<Path>) -> io::Result<()> {
    #[cfg(target_arch = "wasm32")]
    return crate::vfs::remove_all(path.as_ref());
    #[cfg(not(target_arch = "wasm32"))]
    {
        let path = path.as_ref();
        if std::fs::symlink_metadata(path)?.is_dir() {
            std::fs::remove_dir_all(path)
        } else {
            std::fs::remove_file(path)
        }
    }
}
