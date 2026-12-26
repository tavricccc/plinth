//! 工作区 Markdown 笔记全文搜索（支持子串/正则、大小写控制、忽略目录与结果上限）。

use std::collections::HashSet;
use std::path::Path;

use dayleaf_config::{WORKSPACE_DIR, WorkspaceLayout};
use ignore::WalkBuilder;
use regex::RegexBuilder;

use crate::commands::{CliError, Result};
use crate::workspace_fs::read_regular_utf8;

/// 搜索选项。
#[derive(Debug, Clone)]
pub struct SearchOptions {
    pub query: String,
    pub case_sensitive: bool,
    pub regex: bool,
    pub max_results: Option<usize>,
}

/// 单条匹配结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMatch {
    pub file: String,
    /// 1 起行号。
    pub line: usize,
    /// 1 起字符列号。
    pub column: usize,
    /// 匹配所在行的原文（不含行尾换行符）。
    pub text: String,
}

/// 汇总搜索结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchSummary {
    pub matches: Vec<SearchMatch>,
    pub files_matched: usize,
    pub truncated: bool,
}

enum Matcher {
    Literal {
        needle: String,
        case_sensitive: bool,
    },
    Regex(regex::Regex),
}

impl Matcher {
    fn build(opts: &SearchOptions) -> Result<Self> {
        if opts.query.is_empty() {
            return Err(CliError::usage("搜索关键词不能为空"));
        }
        if opts.regex {
            let re = RegexBuilder::new(&opts.query)
                .case_insensitive(!opts.case_sensitive)
                .build()
                .map_err(|err| CliError::usage(format!("无效的正则表达式：{err}")))?;
            Ok(Self::Regex(re))
        } else {
            let needle = if opts.case_sensitive {
                opts.query.clone()
            } else {
                opts.query.to_lowercase()
            };
            Ok(Self::Literal {
                needle,
                case_sensitive: opts.case_sensitive,
            })
        }
    }

    /// 返回 `line` 中首次匹配的 1 起字符列号。
    fn find_column(&self, line: &str) -> Option<usize> {
        match self {
            Matcher::Literal {
                needle,
                case_sensitive: true,
            } => line
                .find(needle.as_str())
                .map(|byte_idx| line[..byte_idx].chars().count() + 1),
            Matcher::Literal {
                needle,
                case_sensitive: false,
            } => {
                let lowered = line.to_lowercase();
                lowered
                    .find(needle.as_str())
                    .map(|byte_idx| lowered[..byte_idx].chars().count() + 1)
            }
            Matcher::Regex(re) => re.find(line).map(|m| line[..m.start()].chars().count() + 1),
        }
    }
}

/// 在 `base` 目录下搜索全部 Markdown 文件（自动尊重 `.gitignore` 并跳过 `.dayleaf` 与 `.git`）。
pub fn search_workspace(
    layout: &WorkspaceLayout,
    base: &Path,
    opts: &SearchOptions,
) -> Result<SearchSummary> {
    let matcher = Matcher::build(opts)?;

    let mut files: Vec<(String, std::path::PathBuf)> = Vec::new();
    let walker = WalkBuilder::new(base)
        .hidden(false)
        .filter_entry(|entry| {
            let name = entry.file_name().to_string_lossy();
            name != WORKSPACE_DIR && name != ".git"
        })
        .build();

    for item in walker {
        let Ok(entry) = item else { continue };
        if !entry.file_type().is_some_and(|ft| ft.is_file()) {
            continue;
        }
        let path = entry.path();
        if !is_markdown_path(path) {
            continue;
        }
        let Some(norm) = layout.normalize_relative(path) else {
            continue;
        };
        files.push((norm, path.to_path_buf()));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut matches = Vec::new();
    let mut matched_files = HashSet::new();
    let mut truncated = false;

    'outer: for (norm, path) in files {
        let Ok(text) = read_regular_utf8(&path, &norm) else {
            continue;
        };
        for (idx, raw_line) in text.lines().enumerate() {
            let line = raw_line.trim_end_matches('\r');
            if let Some(column) = matcher.find_column(line) {
                if opts.max_results.is_some_and(|limit| matches.len() >= limit) {
                    truncated = true;
                    break 'outer;
                }
                matched_files.insert(norm.clone());
                matches.push(SearchMatch {
                    file: norm.clone(),
                    line: idx + 1,
                    column,
                    text: line.to_owned(),
                });
            }
        }
    }

    Ok(SearchSummary {
        files_matched: matched_files.len(),
        matches,
        truncated,
    })
}

fn is_markdown_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "md" | "markdown"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_workspace(label: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("dayleaf-cli-search-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn searches_case_insensitively_regex_and_respects_gitignore() {
        let ws = temp_workspace("basic");
        std::fs::create_dir_all(ws.join(".git")).unwrap();
        std::fs::write(ws.join(".gitignore"), "ignored/\n").unwrap();
        std::fs::create_dir_all(ws.join("ignored")).unwrap();
        std::fs::create_dir_all(ws.join("notes")).unwrap();
        std::fs::create_dir_all(ws.join(".dayleaf")).unwrap();

        std::fs::write(
            ws.join("notes/a.md"),
            "# Hello World\nRust is Fast\nSecond rust line\n",
        )
        .unwrap();
        std::fs::write(ws.join("ignored/secret.md"), "Rust hidden\n").unwrap();
        std::fs::write(ws.join(".dayleaf/meta.md"), "Rust internal\n").unwrap();

        let layout = WorkspaceLayout::new(&ws);

        // Default case-insensitive substring
        let res = search_workspace(
            &layout,
            layout.root(),
            &SearchOptions {
                query: "rust".into(),
                case_sensitive: false,
                regex: false,
                max_results: None,
            },
        )
        .unwrap();
        assert_eq!(res.files_matched, 1);
        assert_eq!(res.matches.len(), 2);
        assert_eq!(res.matches[0].file, "notes/a.md");
        assert_eq!(res.matches[0].line, 2);
        assert_eq!(res.matches[0].column, 1);
        assert_eq!(res.matches[1].line, 3);
        assert_eq!(res.matches[1].column, 8);

        // Case-sensitive
        let cs = search_workspace(
            &layout,
            layout.root(),
            &SearchOptions {
                query: "Rust".into(),
                case_sensitive: true,
                regex: false,
                max_results: None,
            },
        )
        .unwrap();
        assert_eq!(cs.matches.len(), 1);
        assert_eq!(cs.matches[0].line, 2);

        // Regex + limit
        let rx = search_workspace(
            &layout,
            layout.root(),
            &SearchOptions {
                query: r"(?i)hello|rust".into(),
                case_sensitive: false,
                regex: true,
                max_results: Some(2),
            },
        )
        .unwrap();
        assert_eq!(rx.matches.len(), 2);
        assert!(rx.truncated);

        let _ = std::fs::remove_dir_all(&ws);
    }
}
