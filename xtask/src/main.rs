//! 开发自动化：生成测试样本、测量启动与滚动、生成安装包的图标、核对更新签名。
//!
//! ```text
//! cargo xtask samples          生成测试样本到 target/samples/
//! cargo xtask bench [次数] [--record 路径] [--compare 路径]
//!                              构建 release，测启动和滚动，对照预算并落盘趋势（默认启动测 20 次）
//! cargo xtask icons 目录        从应用的 SVG 生成打包用的 PNG 和 ICO
//! cargo xtask theme-preview 主题目录 --out PNG [--sample MD]
//!                              把主题画成一张预览图
//! cargo xtask verify-updates --bundle 目录
//!                              核对发布构建的更新清单与安装包签名
//! ```

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

mod bench;
#[cfg(test)]
mod file_types;
mod icons;
mod samples;
#[cfg(test)]
mod structure;
mod theme_preview;
mod verify_updates;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    let result = match args.first().map(String::as_str) {
        Some("samples") => samples::samples().map(|_| true).map_err(|e| e.to_string()),
        Some("theme-preview") => theme_preview::run(&args[1..]).map(|()| true),
        Some("verify-updates") => verify_updates::run(&args[1..]).map(|()| true),
        Some("icons") if args.len() == 2 => icons::write(Path::new(&args[1])).map(|_| true),
        Some("bench") => bench_options(&args[1..]).and_then(bench::bench),
        _ => {
            eprintln!(
                "用法：cargo xtask samples | bench [次数] [--record 路径] [--compare 路径] | icons 目录 | theme-preview DIR --out PNG [--sample MD] | verify-updates --bundle 目录"
            );
            return ExitCode::from(2);
        }
    };

    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("xtask：{e}");
            ExitCode::FAILURE
        }
    }
}

/// 解析 `bench` 的启动次数、`--record` 历史写入路径与 `--compare` 基线对比路径。
fn bench_options(args: &[String]) -> Result<bench::BenchOptions, String> {
    let mut opts = bench::BenchOptions::with_runs(20);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--record" => {
                opts.record_path =
                    PathBuf::from(args.next().ok_or("--record 后面要跟历史文件路径")?);
            }
            "--compare" => {
                opts.compare_path = Some(PathBuf::from(
                    args.next().ok_or("--compare 后面要跟基线文件路径")?,
                ));
            }
            other => {
                let runs = other
                    .parse::<usize>()
                    .map_err(|_| format!("bench 不认识参数 {other}"))?;
                opts.runs = runs.max(1);
            }
        }
    }
    Ok(opts)
}

/// 返回 workspace 根目录。
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask 在 workspace 根目录下")
        .to_path_buf()
}

/// 构建 release 版的主程序 `plinth`；带 `--locked`，依赖版本与 `Cargo.lock` 一致。
///
/// # Errors
///
/// `cargo build` 启动失败或退出状态非零时返回错误描述。
fn build_release() -> Result<(), String> {
    let status = Command::new(env!("CARGO"))
        .args(["build", "--release", "--locked", "-p", "plinth"])
        .current_dir(root())
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("release 构建失败".into());
    }
    Ok(())
}
