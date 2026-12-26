//! 把 Markdown 中的网络图片存进库，并把链接改为本地文件。

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use dayleaf_editor::paste;
use dayleaf_markdown::resize::readdress_images;
use dayleaf_preview::shrink::shrink_or_keep;

/// 将 Markdown 文本中引用的 `http(s)://` 网络图片拉取并保存到 `folder`，按 `escape_url` 改写本地链接。
/// 有 `quality` 时压缩成 WebP。
///
/// 跳过代码块与行内代码；单个 URL 下载失败时保留原链接；同一 URL 在一次粘贴内复用同一本地副本。
pub(crate) fn localize_remote_markdown_with_options(
    text: &str,
    doc_dir: &Path,
    root: Option<&Path>,
    folder: &Path,
    escape_url: bool,
    quality: Option<u8>,
    fetch: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> (String, Vec<PathBuf>) {
    let mut saved: HashMap<String, Option<PathBuf>> = HashMap::new();
    let rewritten = readdress_images(text, &mut |url| {
        if !crate::app::preview::markdown::is_remote(url) {
            return None;
        }
        let path = saved.entry(url.to_owned()).or_insert_with(|| {
            let bytes = fetch(url).ok()?;
            let name = remote_image_name(url, &bytes);
            let (name, bytes) = shrink_or_keep(name, bytes, quality);
            paste::save_image(folder, &name, &bytes).ok()
        });
        Some(image_link(doc_dir, root, path.as_deref()?, escape_url))
    });
    (rewritten, saved.into_values().flatten().collect())
}

/// 返回写进图片链接的地址：`file` 相对 `doc_dir` 的路径，`escape_url` 为真时做百分号编码。
pub(crate) fn image_link(
    doc_dir: &Path,
    root: Option<&Path>,
    file: &Path,
    escape_url: bool,
) -> String {
    let path = paste::raw_link_path(Some(doc_dir), root, file);
    if escape_url {
        paste::percent_encode_link_path(&path)
    } else {
        path
    }
}

/// 返回保存网络图片 `url` 时用的文件名，扩展名取自网址，没有时按内容 `bytes` 判断。
pub(crate) fn remote_image_name(url: &str, bytes: &[u8]) -> String {
    let no_frag = url.split('#').next().unwrap_or(url);
    let no_query = no_frag.split('?').next().unwrap_or(no_frag);
    let last_seg = no_query.rsplit('/').next().unwrap_or("");
    let raw_stem = Path::new(last_seg)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let stem: String = raw_stem
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let stem = stem.trim_matches('-');
    let stem = if stem.is_empty() {
        "remote-image"
    } else {
        stem
    };

    let url_ext = Path::new(last_seg)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|ext| {
            matches!(
                ext.as_str(),
                "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "avif"
            )
        });
    let ext = url_ext.unwrap_or_else(|| sniff_image_ext(bytes).to_owned());
    format!("{stem}.{ext}")
}

fn sniff_image_ext(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        "jpg"
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        "gif"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "webp"
    } else {
        let head = std::str::from_utf8(&bytes[..bytes.len().min(256)])
            .unwrap_or("")
            .to_ascii_lowercase();
        if head.contains("<svg") { "svg" } else { "png" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localize_remote_markdown_downloads_dedups_and_respects_code() {
        let dir =
            std::env::temp_dir().join(format!("dayleaf-localize-remote-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join("ws");
        let docs = root.join("notes");
        let assets = docs.join("assets");
        std::fs::create_dir_all(&docs).unwrap();

        let calls = std::cell::Cell::new(0usize);
        let fetcher = |url: &str| -> Result<Vec<u8>, String> {
            calls.set(calls.get() + 1);
            if url.contains("missing") {
                return Err("404".to_owned());
            }
            if url.contains("photo") {
                return Ok(vec![0xff, 0xd8, 0xff, 0xe0]);
            }
            Ok(b"\x89PNG\r\n\x1a\npng-data".to_vec())
        };

        let input = concat!(
            "![图一](https://cdn.example.com/images/hero.png \"封面\")\n",
            "![图二](https://cdn.example.com/images/hero.png)\n",
            "![写真](https://cdn.example.com/photo?size=2x)\n",
            "![失效](https://cdn.example.com/missing.png)\n",
            "`![行内](https://cdn.example.com/ignored.png)`\n",
            "```markdown\n![代码](https://cdn.example.com/ignored.png)\n```\n",
        );

        let (rewritten, created) = localize_remote_markdown_with_options(
            input,
            &docs,
            Some(&root),
            &assets,
            false,
            None,
            &fetcher,
        );

        // missing 失败，hero 只请求一次，photo 探测为 jpg：共 2 个创建文件、3 次拉取
        assert_eq!(calls.get(), 3);
        assert_eq!(created.len(), 2);
        assert!(
            rewritten.contains("![图一](assets/hero.png \"封面\")"),
            "{rewritten}"
        );
        assert!(
            rewritten.contains("![图二](assets/hero.png)"),
            "{rewritten}"
        );
        assert!(
            rewritten.contains("![写真](assets/photo.jpg)"),
            "{rewritten}"
        );
        assert!(
            rewritten.contains("![失效](https://cdn.example.com/missing.png)"),
            "{rewritten}"
        );
        assert!(rewritten.contains("`![行内](https://cdn.example.com/ignored.png)`"));
        assert!(
            rewritten.contains("```markdown\n![代码](https://cdn.example.com/ignored.png)\n```")
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
