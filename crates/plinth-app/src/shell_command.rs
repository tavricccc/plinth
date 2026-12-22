//! 命令行入口：让 `plinth .` 在终端里可用。
//!
//! Windows 安装包和 deb 包已经把 `plinth` 加入 `PATH`。macOS 的程序位于 `.app` 内，AppImage 没有固定
//! 路径，由用户执行命令后创建符号链接（[`placement`]）。启动时不自动安装：写入系统目录必须由用户
//! 发起。
//!
//! 从终端启动时，窗口进程转到后台（[`detach`]），命令立即返回；macOS 的应用包由 `LaunchServices`
//! 启动。转到后台之前报告读不了的目标（[`report_unreadable`]），错误仍然回到终端。

#![allow(
    clippy::disallowed_methods,
    reason = "只访问本机：在本机安装命令行入口"
)]

use crate::cli::Args;

/// 符号链接的位置和它指向的程序。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Placement {
    /// 符号链接的路径。
    pub link: std::path::PathBuf,
    /// 链接指向的程序。
    pub target: std::path::PathBuf,
}

/// 安装或卸载的结果。Windows 上没有要安装的，除 `Failed` 外不会用到。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// 已创建链接。
    Installed,
    /// 已移除链接。
    Uninstalled,
    /// 卸载时没有链接。
    NotInstalled,
    /// 链接位置上是其他程序，没有改动。
    Occupied,
    /// 没有写入权限，需要授权。
    Denied,
    /// 其他失败，带系统的错误说明。
    Failed(String),
}

/// 需要授权的安装或卸载结束时送回主线程的结果。
#[derive(Debug)]
pub(crate) struct Done {
    /// 操作的链接。
    pub placement: Placement,
    /// 结果；用户取消授权时为 `None`。
    pub outcome: Option<Outcome>,
}

/// 返回当前运行方式下要创建的链接；Windows、deb 包和开发构建无需安装，返回 `None`。
pub(crate) fn placement() -> Option<Placement> {
    None
}

/// 返回当前环境下的命令行入口链接是否已安装并指向当前程序。
pub(crate) fn is_installed(placement: &Placement) -> bool {
    let _ = placement;
    false
}

/// 非 Unix 平台的 [`placement`] 恒为 `None`，不会调用此函数。
pub(crate) fn install(_: &Placement) -> Outcome {
    Outcome::Failed(String::new())
}

/// 非 Unix 平台的 [`placement`] 恒为 `None`，不会调用此函数。
pub(crate) fn uninstall(_: &Placement) -> Outcome {
    Outcome::Failed(String::new())
}

/// 通过符号链接启动时切换到程序的真实路径，参数和标准输入输出不变。
///
/// macOS 报告的可执行文件路径不解析符号链接，程序要由真实路径定位应用包和同目录的组件。切换失败时
/// 继续运行。
pub(crate) fn enter_real_path() {}

/// 把读不了的目标从 `args` 中移除并报告到标准错误，返回是否有这样的目标。
///
/// 不存在的文件不算错误：打开时新建。临时打开（`--wait`、`-`）留在前台，由后续流程报告。
pub(crate) fn report_unreadable(args: &mut Args) -> bool {
    if args.one_off() {
        return false;
    }
    let count = args.targets.len();
    args.targets
        .retain(|target| match unreadable(&target.path) {
            Some(error) => {
                let path = target.path.display().to_string();
                let message = plinth_i18n::t!("cmd-cli-open-failed", path = path, error = error);
                eprintln!("plinth: {message}");
                false
            }
            None => true,
        });
    args.targets.len() != count
}

/// 返回目标 `path` 读不了的原因；可以打开或尚不存在时返回 `None`。
///
/// 只尝试打开目录和普通文件：打开没有写入端的命名管道会一直阻塞。
fn unreadable(path: &std::path::Path) -> Option<String> {
    let result = std::fs::metadata(path).and_then(|meta| {
        if meta.is_dir() {
            std::fs::read_dir(path).map(|_| ())
        } else if meta.is_file() {
            std::fs::File::open(path).map(|_| ())
        } else {
            Ok(())
        }
    });
    let error = result.err()?;
    (error.kind() != std::io::ErrorKind::NotFound).then(|| error.to_string())
}

/// 从终端启动时，用同样的参数在后台启动窗口进程；已启动时返回真，调用方应当退出。
///
/// Unix 上仅在标准输入是终端时转移；新进程的标准输入不是终端，不会再次转移。Windows 上仅在由启动
/// 脚本启动（[`Args::launcher`]）时转移；新进程的参数不带该标记，不会再次转移。`--wait` 和 `-`
/// 必须留在前台，`--new-instance` 和开发构建留在前台以便查看输出。
pub(crate) fn detach(args: &Args) -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    // 图形界面程序由启动脚本（批处理文件或 shell 脚本）调用时，脚本等待程序退出，命令不会
    // 返回；只有经过启动脚本时才转移。
    if cfg!(debug_assertions) || !args.launcher || stays_in_foreground(args) {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    // 先离开命令行的控制台，新进程因此接不上它：关闭终端时系统会结束接在控制台上的进程。
    crate::windows::detach_console();
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    let child = Command::new(exe)
        .args(crate::cli::without_launcher_flag(
            std::env::args_os().skip(1),
        ))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .spawn();
    match child {
        Ok(child) => {
            crate::windows::allow_foreground(child.id());
            true
        }
        Err(_) => false,
    }
}

/// 这次启动是否必须留在前台。
fn stays_in_foreground(args: &Args) -> bool {
    args.one_off() || args.new_instance
}

/// 返回随应用一同分发的 `plinth-cli` 路径（位于当前可执行文件同目录）。
pub(crate) fn bundled_agent_cli() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let name = "plinth-cli.exe";
    let candidate = exe.parent()?.join(name);
    candidate.is_file().then_some(candidate)
}

/// 检查 `plinth-cli` 是否已安装（Unix 下检查 `~/.local/bin/plinth-cli` 是否指向当前随附二进制）。
pub(crate) fn agent_cli_installed() -> bool {
    bundled_agent_cli().is_some()
}

/// 将随附的 `plinth-cli` 符号链接到 `~/.local/bin/plinth-cli`（若目标已是符号链接则覆盖，不覆盖普通文件）。
pub(crate) fn install_agent_cli() -> std::io::Result<std::path::PathBuf> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "CLI symlink installation is only used on Unix",
    ))
}
