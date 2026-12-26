//! 代码结构的测试：crate 之间的依赖方向、各 crate 重复的 clippy 设置、`dayleaf-app` 内各层的边界。

use std::path::{Path, PathBuf};

use crate::root;

/// 各 crate 允许依赖的 workspace 内的包；依赖只能指向更底层的 crate，未列出的 crate 不允许依赖
/// 任何内部包。
///
/// `dayleaf-mobile-ffi` 是 iOS 应用的核心，不依赖窗口、渲染和编辑器。
const LAYERS: &[(&str, &[&str])] = &[
    ("dayleaf", &["app"]),
    ("dayleaf-cli", &["config", "core", "preview"]),
    (
        "dayleaf-mobile-ffi",
        &[
            "config", "core", "i18n", "markdown", "preview", "syntax", "theme", "typst",
        ],
    ),
    (
        "dayleaf-app",
        &[
            "backend", "config", "core", "cpui", "editor", "emoji", "i18n", "markdown", "preview",
            "render", "richtext", "syntax", "theme", "typeset", "typst", "version",
        ],
    ),
    ("dayleaf-cpui", &["render"]),
    (
        "dayleaf-richtext",
        &["core", "markdown", "render", "syntax", "theme", "typeset"],
    ),
    (
        "dayleaf-editor",
        &["backend", "config", "core", "i18n", "preview", "syntax"],
    ),
    (
        "dayleaf-typeset",
        &["emoji", "i18n", "markdown", "render", "syntax", "theme"],
    ),
    (
        "dayleaf-config",
        &["backend", "core", "i18n", "markdown", "syntax"],
    ),
    ("dayleaf-preview", &["backend", "core", "i18n", "markdown"]),
    ("dayleaf-syntax", &["core"]),
    ("dayleaf-core", &["emoji"]),
    ("dayleaf-render", &["config", "emoji", "theme"]),
    (
        "xtask",
        &[
            "config", "preview", "render", "syntax", "theme", "typeset", "version",
        ],
    ),
];

/// workspace 中各 crate 的目录：`crates/` 下的每个目录和 `xtask`。
fn members() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root().join("crates"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|dir| dir.join("Cargo.toml").is_file())
        .collect();
    dirs.push(root().join("xtask"));
    dirs
}

/// 返回 `path`（文件或目录）中不满足要求的代码行，写成「文件:行号」；`violates` 判断去掉注释的
/// 一行，测试代码和 `skip` 目录不检查。
fn violations(path: &Path, skip: &Path, violates: &dyn Fn(&str) -> bool) -> Vec<String> {
    let name = path.file_name().unwrap().to_string_lossy();
    if path.with_extension("") == skip || matches!(&*name, "snapshot" | "tests" | "tests.rs") {
        return Vec::new();
    }
    if path.is_dir() {
        return std::fs::read_dir(path)
            .unwrap()
            .flat_map(|entry| violations(&entry.unwrap().path(), skip, violates))
            .collect();
    }
    let text = std::fs::read_to_string(path).unwrap();
    text.lines()
        .enumerate()
        .filter(|(_, line)| violates(line.split("//").next().unwrap_or(line)))
        .map(|(number, _)| format!("{}:{}", path.display(), number + 1))
        .collect()
}

/// `code` 中 `word` 的每次出现：（之前的文字，之后的文字）。
fn occurrences<'a>(code: &'a str, word: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
    code.match_indices(word)
        .map(move |(at, _)| (&code[..at], &code[at + word.len()..]))
}

#[test]
fn workspace_dependencies_follow_the_layers() {
    let mut wrong = Vec::new();
    for dir in members() {
        let manifest = std::fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        let name = (manifest.lines())
            .find_map(|line| line.strip_prefix("name = "))
            .map(|name| name.trim_matches('"'))
            .unwrap();
        let allowed = (LAYERS.iter())
            .find(|(listed, _)| *listed == name)
            .map_or(&[][..], |(_, deps)| deps);
        for line in manifest.lines() {
            let key = line.split(['=', '.', ' ']).next().unwrap_or_default();
            if let Some(dep) = key.strip_prefix("dayleaf-")
                && !allowed.contains(&dep)
            {
                wrong.push(format!("{name} → {key}"));
            }
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
}

/// clippy 只读取离源文件最近的一份配置，crate 自己的配置必须重复根目录的全部设置。
#[test]
fn crate_clippy_configs_repeat_the_root_settings() {
    let read = |dir: &Path| std::fs::read_to_string(dir.join("clippy.toml"));
    let base = read(&root()).unwrap();
    for dir in members() {
        let Ok(copy) = read(&dir) else { continue };
        for line in base
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
        {
            assert!(
                copy.lines().any(|own| own == line),
                "{} 的 clippy.toml 缺少：{line}",
                dir.display()
            );
        }
    }
}

/// `dayleaf-app` 的逻辑层（`app/`）只在帧入口调用绘制层，并以字段持有绘制缓存的类型；写作页
/// （`app/workspace/writing`）目前直接使用绘制层的命中结果，不检查。
#[test]
fn app_logic_does_not_reference_the_view() {
    const ALLOWED: [&str; 5] = ["draw", "base", "LineTokens", "MinimapRows", "RulerCache"];
    let references_view = |code: &str| {
        occurrences(code, "view::").any(|(before, after)| {
            !before.ends_with(|c: char| c.is_alphanumeric() || c == '_')
                && !ALLOWED.iter().any(|name| after.starts_with(name))
        })
    };
    let src = root().join("crates/dayleaf-app/src");
    let writing = src.join("app/workspace/writing");
    let mut found = Vec::new();
    for path in ["app", "app.rs"] {
        found.extend(violations(&src.join(path), &writing, &references_view));
    }
    assert_eq!(found, Vec::<String>::new());
}

/// `dayleaf-app` 只在滚动模块（`app/scroll/`）中写入编辑区的滚动位置 `scroll_line`：赋值、复合赋值
/// 和可变借用都算写入。
#[test]
fn scroll_line_is_written_only_by_the_scroll_module() {
    let writes = |code: &str| {
        occurrences(code, "scroll_line").any(|(before, after)| {
            let after = after.trim_start();
            let assigns = ["+=", "-=", "*=", "/="]
                .iter()
                .any(|op| after.starts_with(op))
                || (after.starts_with('=') && !after.starts_with("==") && !after.starts_with("=>"));
            let start = before.rfind([' ', '(', ',']).map_or(0, |i| i + 1);
            assigns || before[..start].trim_end().ends_with("&mut")
        })
    };
    assert!(writes("doc.scroll_line = 1.0;"));
    assert!(writes("std::mem::swap(&mut doc.scroll_line, &mut row);"));
    assert!(!writes("(Some(at), _) if at == doc.scroll_line => {"));

    let src = root().join("crates/dayleaf-app/src");
    let found = violations(&src, &src.join("app/scroll"), &writes);
    assert_eq!(found, Vec::<String>::new());
}
