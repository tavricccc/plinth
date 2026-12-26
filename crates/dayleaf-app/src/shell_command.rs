//! 命令行入口：让 `dayleaf .` 在终端里可用。
//!
//! 从终端启动时，窗口进程转到后台（[`detach`]），命令立即返回。转到后台之前报告读不了的目标（[`report_unreadable`]），错误仍然回到终端。

#![allow(
    clippy::disallowed_methods,
    reason = "只访问本机：检查命令行的目标，启动窗口进程"
)]

use crate::cli::Args;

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
                let message = dayleaf_i18n::t!("cmd-cli-open-failed", path = path, error = error);
                eprintln!("dayleaf: {message}");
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
/// 仅在由启动脚本启动（[`Args::launcher`]）时转移；新进程的参数不带该标记，不会再次转移。
/// `--wait` 和 `-` 必须留在前台，`--new-instance` 和开发构建留在前台以便查看输出。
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

/// 随应用一同分发的 `dayleaf-cli` 是否存在（位于当前可执行文件同目录）。
pub(crate) fn agent_cli_installed() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join("dayleaf-cli.exe").is_file()))
        .unwrap_or(false)
}
