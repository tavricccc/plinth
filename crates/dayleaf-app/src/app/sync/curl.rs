//! 基于系统 `curl` 的轻量 HTTPS 请求封装：请求头与认证凭据全部经标准输入 `--config -` 传入，绝不出现在命令行参数中，也不经由 Shell 解释。

use std::io::Write;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};

use dayleaf_config::sync::cloud::offline;

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

pub(crate) struct HttpResponse {
    pub status: u16,
    pub etag: Option<String>,
    pub body: Vec<u8>,
}

struct TempPayload(Option<PathBuf>);

impl Drop for TempPayload {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            let _ = dayleaf_backend::fs::remove_file(&path);
        }
    }
}

pub(crate) fn http_request(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: Option<&[u8]>,
) -> Result<HttpResponse, String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Only http/https endpoints are supported for sync.".to_owned());
    }

    let temp_path = if let Some(data) = body {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let p = std::env::temp_dir().join(format!(
            "dayleaf-sync-payload-{}-{seq}.bin",
            std::process::id()
        ));
        dayleaf_backend::fs::write(&p, data)
            .map_err(|e| format!("Failed staging sync payload: {e}"))?;
        Some(p)
    } else {
        None
    };
    let payload_guard = TempPayload(temp_path.clone());

    let mut cfg = String::new();
    cfg.push_str(&format!("url = \"{}\"\n", escape_curl_config(url)));
    cfg.push_str(&format!("request = \"{}\"\n", escape_curl_config(method)));
    for (k, v) in headers {
        cfg.push_str(&format!(
            "header = \"{}: {}\"\n",
            escape_curl_config(k),
            escape_curl_config(v)
        ));
    }

    let mut cmd = crate::web::curl();
    if method == "HEAD" {
        cmd.arg("--head");
    }
    cmd.args([
        "--silent",
        "--show-error",
        // A large attachment may take minutes. Only a transfer that stands still is given up.
        "--connect-timeout",
        "15",
        "--speed-limit",
        "1",
        "--speed-time",
        "30",
        // Or the reply of a proxy to CONNECT would be taken for that of the server.
        "--suppress-connect-headers",
        "--dump-header",
        "-",
        "--config",
        "-",
    ]);
    if let Some(ref p) = payload_guard.0 {
        let at_arg = format!("@{}", p.display());
        cmd.arg("--data-binary").arg(at_arg);
    }
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to invoke curl: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(cfg.as_bytes())
            .map_err(|e| format!("Failed writing curl config: {e}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|e| format!("Failed waiting for curl: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(offline(&if stderr.is_empty() {
            format!("curl exited with {}", output.status)
        } else {
            stderr
        }));
    }

    parse_http_dump(&output.stdout)
}

fn escape_curl_config(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\r', '\n'], "")
}

fn parse_http_dump(raw: &[u8]) -> Result<HttpResponse, String> {
    let mut offset = 0usize;
    loop {
        let slice = &raw[offset..];
        let Some(split) = find_header_end(slice) else {
            return Err("Malformed HTTP response from sync server.".to_owned());
        };
        let (hdr_len, sep_len) = split;
        let hdr_text = String::from_utf8_lossy(&slice[..hdr_len]);
        let status = hdr_text
            .lines()
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|code| code.parse::<u16>().ok())
            .unwrap_or(0);
        if (100..200).contains(&status) {
            offset += hdr_len + sep_len;
            continue;
        }
        let mut etag = None;
        for line in hdr_text.lines().skip(1) {
            if let Some((k, v)) = line.split_once(':')
                && k.trim().eq_ignore_ascii_case("etag")
            {
                // Weak where the server compressed the reply; the version is the same.
                let tag = v.trim().trim_start_matches("W/").trim_matches('"');
                etag = Some(tag.to_owned());
            }
        }
        let body = slice[hdr_len + sep_len..].to_vec();
        return Ok(HttpResponse { status, etag, body });
    }
}

fn find_header_end(buf: &[u8]) -> Option<(usize, usize)> {
    for i in 0..buf.len() {
        if buf[i..].starts_with(b"\r\n\r\n") {
            return Some((i, 4));
        }
        if buf[i..].starts_with(b"\n\n") {
            return Some((i, 2));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interim_replies_and_weak_tags_are_taken_apart() {
        let raw = b"HTTP/1.1 100 Continue\r\n\r\nHTTP/2 103\r\nlink: x\r\n\r\n\
            HTTP/2 200\r\nETag: W/\"12\"\r\n\r\nbody\r\n\r\nmore";
        let reply = parse_http_dump(raw).unwrap();
        assert_eq!((reply.status, reply.etag.as_deref()), (200, Some("12")));
        assert_eq!(reply.body, b"body\r\n\r\nmore");
    }
}
