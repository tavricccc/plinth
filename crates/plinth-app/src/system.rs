//! 交给系统处理的操作：用默认应用打开文件，在文件管理器中显示文件，在外部终端中打开目录，
//! 以及把文件移到回收站。
//!
//! 各函数通过子进程或平台接口完成：子进程由后台线程回收，调用线程不等待其结束。

#![allow(
    clippy::disallowed_methods,
    reason = "只访问本机：读取本机的系统设置和已安装的程序"
)]

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// 返回「显示文件所在位置」按钮上的文字（按当前界面语言）。
///
/// 文字随平台改变：macOS 上取自 `common-reveal-in-finder`，其他平台取自
/// `common-reveal-in-folder`。
pub fn reveal_label() -> &'static str {
    plinth_i18n::t!("common-reveal-in-folder")
}

/// 用系统为该类文件设置的默认应用打开 `path`。
///
/// # Errors
///
/// 无法启动系统的打开命令（`open`、`rundll32`、`xdg-open`）时返回 `io::Error`。
pub fn open_with_default_app(path: &Path) -> io::Result<()> {
    // 不经过 `cmd /C start`：`cmd` 会解释参数中的 `&`、`|`、`%`，网址或文件名中的这些
    // 字符可以拼出另一条命令。`url.dll` 的 `FileProtocolHandler` 按默认应用打开网址和文件，
    // 参数原样交给它，不再经过任何解释。
    spawn(
        Command::new("rundll32.exe")
            .arg("url.dll,FileProtocolHandler")
            .arg(path),
    )
}

/// 目录当前所属的同步提供方（本地路径或系统云盘客户端托管）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SyncProvider {
    ICloud,
    OneDrive,
    Dropbox,
    GoogleDrive,
    Local,
}

impl SyncProvider {
    /// 是否由操作系统的云盘客户端托管；为真时禁止叠加内置后台同步。
    pub(crate) fn is_system_managed(self) -> bool {
        !matches!(self, Self::Local)
    }

    /// 在设置页「常用文件夹与同步」列表显示的来源标签。
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::ICloud => plinth_i18n::t!("settings-sync-provider-icloud"),
            Self::OneDrive => plinth_i18n::t!("settings-sync-provider-onedrive"),
            Self::Dropbox => plinth_i18n::t!("settings-sync-provider-dropbox"),
            Self::GoogleDrive => plinth_i18n::t!("settings-sync-provider-google-drive"),
            Self::Local => plinth_i18n::t!("settings-sync-provider-local"),
        }
    }
}

/// macOS stores iCloud Drive and app containers under the user's Library/Mobile Documents.
pub(crate) fn is_icloud_folder(path: &Path) -> bool {
    if false
        && path
            .ancestors()
            .any(|dir| dir.ends_with("Library/Mobile Documents"))
    {
        return true;
    }
    return path.components().any(|comp| {
        let text = comp.as_os_str().to_string_lossy();
        text.eq_ignore_ascii_case("iCloudDrive") || text.eq_ignore_ascii_case("iCloud Drive")
    });
    false
}

/// 根据本地路径推断目录是否处于常见系统云盘客户端托管之下。
pub(crate) fn detect_sync_provider(path: &Path) -> SyncProvider {
    if is_icloud_folder(path) {
        return SyncProvider::ICloud;
    }
    for comp in path.components() {
        let seg = comp.as_os_str().to_string_lossy();
        let lower = seg.to_ascii_lowercase();
        if lower == "onedrive" || lower.starts_with("onedrive - ") || lower.starts_with("onedrive-")
        {
            return SyncProvider::OneDrive;
        }
        if lower == "dropbox" || lower.starts_with("dropbox-") || lower.starts_with("dropbox (") {
            return SyncProvider::Dropbox;
        }
        if lower == "google drive"
            || lower == "googledrive"
            || lower.starts_with("googledrive-")
            || lower.starts_with("google drive - ")
        {
            return SyncProvider::GoogleDrive;
        }
    }
    SyncProvider::Local
}

/// 返回本机已登录且可访问的标准 iCloud 云盘根目录。
pub(crate) fn icloud_drive_root() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE")?;
    let root = PathBuf::from(home).join("iCloudDrive");
    root.is_dir().then_some(root)
}

/// 本机 iCloud 快捷目录来源类型（已签名专属图标容器 或 无签名回退标准云盘）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IcloudFolderKind {
    /// 无签名 / ad-hoc 构建下的标准 iCloud 云盘 `Plinth` 目录。
    StandardDrive,
}

/// 优先探测 macOS 专属 iCloud Ubiquity Container；未签名或无容器权限时平滑回退至标准 iCloud Drive `Plinth`。
pub(crate) fn resolve_icloud_folder() -> Option<(PathBuf, IcloudFolderKind)> {
    icloud_drive_root().map(|root| (root.join("Plinth"), IcloudFolderKind::StandardDrive))
}

/// 返回本机一键创建或接入的标准 iCloud `Plinth` 工作区路径（专属容器可用时自动升级）。
pub(crate) fn default_icloud_folder() -> Option<PathBuf> {
    resolve_icloud_folder().map(|(path, _)| path)
}

/// 返回当前用户的主目录：Unix 取 `HOME`，Windows 优先取 `USERPROFILE`（其次 `HOME`）。
pub(crate) fn home_dir() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE")
        .filter(|h| !h.is_empty())
        .or_else(|| std::env::var_os("HOME").filter(|h| !h.is_empty()));
    home.map(PathBuf::from)
}

/// 将用户主目录前缀缩写为 `~`，便于在设置列表展示简洁路径。
pub(crate) fn abbreviate_home(path: &Path) -> String {
    if let Some(home) = home_dir()
        && let Ok(rel) = path.strip_prefix(&home)
    {
        if rel.as_os_str().is_empty() {
            return "~".to_owned();
        }
        let rel = rel.display().to_string();
        let rel = rel.replace('\\', "/");
        return format!("~/{rel}");
    }
    path.display().to_string()
}

pub(crate) fn is_dataless(metadata: &std::fs::Metadata) -> bool {
    return plinth_backend::is_cloud_placeholder(metadata);
}

/// 用默认浏览器打开本地网页 `path`。
///
/// macOS 上交给系统中负责打开 `https` 链接的应用，因为 `.html` 文件的默认应用可能是编辑器；
/// 其他平台上 `.html` 的默认应用通常是浏览器，因此按默认应用打开。
///
/// # Errors
///
/// 无法启动系统的打开命令时返回 `io::Error`。
pub fn open_in_browser(path: &Path) -> io::Result<()> {
    open_with_default_app(path)
}

/// 可以交给系统打开的链接协议。
///
/// 链接来自文档和终端中程序的输出，不可信，显示的文字也可以与实际地址不同。交给系统打开时，
/// `file:` 会运行 `.app`、`.command`，`smb:` 会挂载远程目录，其他协议会启动注册了该协议的
/// 应用。因此只放行网页和邮件，本地文件由调用方在编辑区中打开。
const URL_SCHEMES: &[&str] = &["http", "https", "mailto"];

/// 链接 `url` 的协议是否在 [`URL_SCHEMES`] 中（不区分大小写）。
pub fn openable_url(url: &str) -> bool {
    url.split_once(':')
        .is_some_and(|(scheme, _)| URL_SCHEMES.iter().any(|s| s.eq_ignore_ascii_case(scheme)))
}

/// 用系统的默认应用打开链接 `url`，只打开 [`URL_SCHEMES`] 中的协议。
///
/// # Errors
///
/// - 协议不在 [`URL_SCHEMES`] 中时返回 `io::ErrorKind::PermissionDenied`。
/// - 无法启动系统的打开命令时返回 `io::Error`。
pub fn open_url(url: &str) -> io::Result<()> {
    if !openable_url(url) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            plinth_i18n::t!("common-link-scheme-not-allowed"),
        ));
    }
    open_with_default_app(Path::new(url))
}

/// 把文件或目录移到废纸篓（回收站）。
///
/// macOS 和 Windows 上交给系统；其他 Unix 平台按 freedesktop.org 的 Trash 规范写入回收站，与
/// 文件管理器共用同一个回收站。
///
/// # Errors
///
/// 系统拒绝移动、用户取消、`path` 无法转换时返回 `io::Error`；平台没有回收站时返回
/// `io::ErrorKind::Unsupported`。
pub fn move_to_trash(path: &Path) -> io::Result<()> {
    crate::windows::move_to_recycle_bin(path)
}

/// 在文件管理器中显示并选中 `path`。
///
/// macOS 以外的 Unix 平台上经 D-Bus 的 `org.freedesktop.FileManager1` 接口请桌面的文件管理器
/// 选中它；没有该服务时只打开所在的目录。`path` 不存在时打开其父目录。
///
/// # Errors
///
/// 无法启动系统的文件管理器命令时返回 `io::Error`；D-Bus 的调用在后台进行，不报告错误。
pub fn reveal_in_file_manager(path: &Path) -> io::Result<()> {
    if !path.exists() {
        let folder = path.parent().unwrap_or(path);
        return open_with_default_app(folder);
    }

    use std::os::windows::process::CommandExt;
    spawn(Command::new("explorer").raw_arg(explorer_select(path)))
}

/// 返回让资源管理器选中 `path` 的命令行参数，原样传给 `explorer`。
///
/// 引号只包含路径：整个参数加引号时 `explorer` 无法解析，会改为打开默认的目录。
fn explorer_select(path: &Path) -> std::ffi::OsString {
    let mut select = std::ffi::OsString::from("/select,\"");
    select.push(path);
    select.push("\"");
    select
}

/// 启动子进程，并在后台线程中等待其结束，避免留下僵尸进程。
///
/// 测试中不实际启动：测试会模拟按键和菜单操作，真实启动会弹出文件管理器、浏览器或终端的窗口。
fn spawn(command: &mut Command) -> io::Result<()> {
    if cfg!(test) {
        return Ok(());
    }
    let mut child = command.spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// 返回当前本地时间：年、月、日、时、分、秒。
#[allow(unsafe_code)] // GetLocalTime
pub fn local_time() -> (i32, i32, i32, i32, i32, i32) {
    let mut t = std::mem::MaybeUninit::zeroed();
    // SAFETY: `GetLocalTime` 只写传入的结构体，不会失败。
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(t.as_mut_ptr()) };
    // SAFETY: 调用后结构体已初始化。
    let t: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { t.assume_init() };
    let field = i32::from;
    let (y, mo, d) = (field(t.wYear), field(t.wMonth), field(t.wDay));
    (y, mo, d, field(t.wHour), field(t.wMinute), field(t.wSecond))
}

/// 将 Unix 秒时间戳换算为本地时间：年、月、日、时、分、秒。
#[allow(unsafe_code)] // FileTimeToSystemTime / SystemTimeToTzSpecificLocalTime
pub fn local_time_from_secs(secs: i64) -> (i32, i32, i32, i32, i32, i32) {
    use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    // FILETIME counts 100 ns ticks since 1601-01-01 UTC.
    let Some(ticks) = secs
        .checked_add(11_644_473_600)
        .and_then(|s| s.checked_mul(10_000_000))
        .and_then(|t| u64::try_from(t).ok())
    else {
        return civil_from_unix_secs(secs);
    };
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = std::mem::MaybeUninit::<SYSTEMTIME>::zeroed();
    let mut local = std::mem::MaybeUninit::<SYSTEMTIME>::zeroed();
    // SAFETY: both calls only read the input and write the output struct; they return 0 on
    // failure, in which case the outputs are not read.
    let ok = unsafe {
        FileTimeToSystemTime(&file, utc.as_mut_ptr()) != 0
            && SystemTimeToTzSpecificLocalTime(std::ptr::null(), utc.as_ptr(), local.as_mut_ptr())
                != 0
    };
    if !ok {
        return civil_from_unix_secs(secs);
    }
    // SAFETY: initialized by the successful calls above.
    let t = unsafe { local.assume_init() };
    let field = i32::from;
    let (y, mo, d) = (field(t.wYear), field(t.wMonth), field(t.wDay));
    (y, mo, d, field(t.wHour), field(t.wMinute), field(t.wSecond))
}

fn civil_from_unix_secs(secs: i64) -> (i32, i32, i32, i32, i32, i32) {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hour = (rem / 3600) as i32;
    let min = ((rem % 3600) / 60) as i32;
    let sec = (rem % 60) as i32;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let mut year = i64::from(yoe) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as i32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as i32;
    if month <= 2 {
        year += 1;
    }
    (year as i32, month, day, hour, min, sec)
}

#[cfg(test)]
mod tests;
