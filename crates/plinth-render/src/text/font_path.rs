//! 按名字查字体文件：在系统和当前用户的字体目录中按文件名查找。

use std::path::PathBuf;

/// 解析出的字体：所在的文件、PostScript 名以及字体集合中的下标。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct FontFile {
    /// 字体文件路径。
    pub path: PathBuf,
    /// 字体的 PostScript 名；`.ttc` / `.otc` 集合中靠该名字确定是第几个字体。
    ///
    /// 为 `None` 时使用 `index`，再否则取第一个。
    pub postscript: Option<String>,
    /// 字体集合文件中的下标；单个字体文件时为 `None`。
    pub index: Option<u32>,
}

impl FontFile {
    /// 创建指向文件中第一个字体的条目。
    pub(crate) fn first(path: impl Into<PathBuf>) -> FontFile {
        FontFile {
            path: path.into(),
            postscript: None,
            index: None,
        }
    }
}

/// 字族中匹配到的字体，以及实际取到的变体。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FaceMatch {
    /// 字体所在的文件。
    pub file: FontFile,
    /// 实际取到的字体是否为粗体；字族里没有粗体时取到常规体，此时为假。
    pub bold: bool,
    /// 实际取到的字体是否为斜体；字族里没有斜体时取到常规体，此时为假。
    pub italic: bool,
}

/// 按字族名和粗体、斜体查找字体文件；字族不存在时返回 `None`。
///
/// 尝试「字族 Bold Italic」等文件名。
/// 返回的实际样式读取自打开的字体文件。
pub(crate) fn resolve_face(family: &str, bold: bool, italic: bool) -> Option<FaceMatch> {
    let styled = match (bold, italic) {
        (true, true) => Some(format!("{family} Bold Italic")),
        (true, false) => Some(format!("{family} Bold")),
        (false, true) => Some(format!("{family} Italic")),
        (false, false) => None,
    };
    styled
        .and_then(|name| resolve_file_name(&name))
        .or_else(|| resolve_file_name(family))
        .map(FaceMatch::of)
}

impl FaceMatch {
    /// 从字体文件自身读取实际的粗体、斜体属性；打不开时按常规体处理。
    fn of(file: FontFile) -> FaceMatch {
        let (bold, italic) = super::face::actual_style(&file).unwrap_or_default();
        FaceMatch { file, bold, italic }
    }
}

/// 返回字体目录下的全部文件，每项是（规范化文件名，路径）。
///
/// 字体目录只在第一次调用时遍历一遍并建立索引，之后都使用这份索引。程序运行期间新安装的字体
/// 需要重启后才能找到。
pub(super) fn font_index() -> &'static [(String, PathBuf)] {
    static INDEX: std::sync::OnceLock<Vec<(String, PathBuf)>> = std::sync::OnceLock::new();
    INDEX.get_or_init(|| {
        let mut files = Vec::new();
        for dir in font_dirs() {
            walk(&dir, &mut files, 0);
        }
        // 同一名字命中多个文件时，按路径排序取第一个，使结果稳定。
        files.sort_by(|a, b| a.1.cmp(&b.1));
        files
    })
}

/// 返回文件名匹配字体名 `name` 的字体文件；优先打开字族内最接近常规体（400）的可绘制字面，
/// 结果按规范化名字缓存。
pub(super) fn resolve_file_name(name: &str) -> Option<FontFile> {
    use std::collections::HashMap;
    use std::sync::{Mutex, PoisonError};

    static FOUND: Mutex<Option<HashMap<String, Option<FontFile>>>> = Mutex::new(None);
    let lock = || FOUND.lock().unwrap_or_else(PoisonError::into_inner);
    let key = normalize(name);
    if let Some(found) = lock().as_ref().and_then(|found| found.get(&key)) {
        return found.clone();
    }
    let found = by_file_name(font_index(), name);
    lock()
        .get_or_insert_with(HashMap::new)
        .insert(key, found.clone());
    found
}

/// 从 `index` 中文件名前缀匹配 `name` 的可绘制字面里，选出同族且最接近常规体（400）的字面
/// （见 [`regular_rank`](super::font_list::regular_rank)）。
fn by_file_name(index: &[(String, PathBuf)], name: &str) -> Option<FontFile> {
    use super::face::{font_count, fonts, load, postscript_name, select};
    use super::font_list::{family_name, regular_rank};

    let target = normalize(name);
    if target.is_empty() {
        return None;
    }
    let mut best = None;
    for (_, path) in index
        .iter()
        .filter(|(stem, path)| stem.starts_with(&target) && is_font_file(path))
    {
        let Some(data) = load(path) else {
            continue;
        };
        let count = font_count(&data);
        for (face, font) in fonts(&data) {
            let file = match count {
                1 => FontFile::first(path.clone()),
                _ => FontFile {
                    path: path.clone(),
                    postscript: postscript_name(&font),
                    index: Some(face),
                },
            };
            if select(&data, file.postscript.as_deref(), file.index).is_none() {
                continue;
            }
            let other_family = family_name(&font).is_none_or(|family| normalize(&family) != target);
            let rank = (other_family, regular_rank(&font));
            if best.as_ref().is_none_or(|(least, _)| rank < *least) {
                best = Some((rank, file));
            }
        }
    }
    best.map(|(_, file)| file)
        .or_else(|| matching_file_name(name, index).map(|path| FontFile::first(path.clone())))
}

/// 路径是否为 TrueType / OpenType 字体或集合文件。
pub(super) fn is_font_file(path: &std::path::Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        ["ttf", "otf", "ttc", "otc"]
            .iter()
            .any(|known| e.eq_ignore_ascii_case(known))
    })
}

fn matching_file_name<'a>(name: &str, files: &'a [(String, PathBuf)]) -> Option<&'a PathBuf> {
    let target = normalize(name);
    if target.is_empty() {
        return None;
    }
    let regular = format!("{target}regular");
    files
        .iter()
        .filter(|(stem, _)| stem.starts_with(&target))
        .min_by_key(|(stem, _)| {
            if stem == &target {
                0
            } else if stem == &regular
                || stem
                    .strip_prefix(&regular)
                    .is_some_and(|s| s.starts_with('['))
            {
                1
            } else if stem
                .strip_prefix(&target)
                .is_some_and(|s| s.starts_with('['))
            {
                2
            } else {
                3
            }
        })
        .map(|(_, path)| path)
}

/// 返回 Windows 的系统字体目录，即系统目录（`%SystemRoot%`，不一定在 C 盘）下的 `Fonts`。
pub(crate) fn windows_fonts() -> PathBuf {
    std::env::var_os("SystemRoot")
        .or_else(|| std::env::var_os("windir"))
        .map_or_else(|| PathBuf::from("C:\\Windows"), PathBuf::from)
        .join("Fonts")
}

/// 返回要查找的字体目录，包括系统的和当前用户的。
pub(super) fn font_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![windows_fonts()];
    // 仅为当前用户安装的字体。
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(PathBuf::from(local).join("Microsoft\\Windows\\Fonts"));
    }
    dirs
}

/// 返回规范化后的字体名：去掉空格、连字符和下划线并转为小写。
///
/// 字体名中的空格、连字符和下划线不一定出现在文件名里，比较前要统一去掉。
pub(super) fn normalize(name: &str) -> String {
    name.to_ascii_lowercase().replace([' ', '-', '_'], "")
}

/// 递归遍历 `dir`，把每个文件的（规范化文件名，路径）收集到 `out`。
///
/// 目录深度超过 6 层时停止遍历，以限制开销。
pub(super) fn walk(dir: &std::path::Path, out: &mut Vec<(String, PathBuf)>, depth: usize) {
    if depth > 6 {
        return;
    }

    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, out, depth + 1);
            continue;
        }

        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        out.push((normalize(stem), path));
    }
}

#[cfg(test)]
mod tests;
