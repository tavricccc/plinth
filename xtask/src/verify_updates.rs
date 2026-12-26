//! 核对发布构建生成的 appcast 签名与安装包载荷签名是否一致。

use std::path::{Path, PathBuf};

use ed25519_dalek::{Signature, VerifyingKey};

const SPARKLE: &str = "http://www.andymatuschak.org/xml-namespaces/sparkle";

/// 签名的更新清单在 `updates` 目录中的文件名。
const FEED: &str = "appcast-windows.xml";

/// 各安装包：（清单中的 `installer`，所在目录，文件名在版本号之后的部分）。
const PACKAGES: [(&str, &str, &str); 2] = [
    ("nsis", "nsis", "windows-x64-setup.exe"),
    ("msi", "msi", "windows-x64.msi"),
];

/// 解析 CLI 参数并校验签名的 appcast 与安装包。
///
/// # Errors
///
/// 参数有误、`DAYLEAF_UPDATE_PUBLIC_KEY` 缺失或无效、文件读取失败、XML 或签名不匹配时返回错误。
pub fn run(args: &[String]) -> Result<(), String> {
    let mut bundle = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--bundle" => {
                let value = iter.next().ok_or("--bundle 后面要跟目录路径")?;
                bundle = Some(PathBuf::from(value));
            }
            other => return Err(format!("verify-updates 不认识参数 {other}")),
        }
    }
    let bundle = bundle.ok_or("verify-updates 需要 --bundle <目录>")?;
    let encoded = std::env::var("DAYLEAF_UPDATE_PUBLIC_KEY")
        .map_err(|_| "未设置环境变量 DAYLEAF_UPDATE_PUBLIC_KEY".to_owned())?;
    verify_bundle(&bundle, &encoded, dayleaf_version::VERSION)
}

/// 核对 `bundle` 目录下的 appcast 与对应更新包，确认版本号、文件长度及 Ed25519 签名全部匹配。
///
/// # Errors
///
/// 公钥无效、appcast 签名失败、XML 缺少对应条目或载荷长度/签名不匹配时返回错误描述。
pub fn verify_bundle(
    bundle: &Path,
    encoded_public_key: &str,
    expected_version: &str,
) -> Result<(), String> {
    let key = parse_public_key(encoded_public_key)
        .ok_or("DAYLEAF_UPDATE_PUBLIC_KEY 不是有效的 Ed25519 公钥")?;
    let feed_path = bundle.join("updates").join(FEED);
    let feed_bytes =
        std::fs::read(&feed_path).map_err(|e| format!("无法读取 {}：{e}", feed_path.display()))?;
    let signed = signed_part(&feed_bytes, &key)
        .ok_or_else(|| format!("{} 的 appcast 签名校验失败", feed_path.display()))?;
    let xml = std::str::from_utf8(signed)
        .map_err(|e| format!("{} 不是有效的 UTF-8：{e}", feed_path.display()))?;
    let doc = roxmltree::Document::parse(xml)
        .map_err(|e| format!("无法解析 {}：{e}", feed_path.display()))?;

    for &(installer, directory, suffix) in &PACKAGES {
        let item = newest_for_installer(&doc, installer).ok_or_else(|| {
            format!(
                "{} 中找不到 installer={installer} 的更新条目",
                feed_path.display()
            )
        })?;
        if item.version != expected_version {
            return Err(format!(
                "appcast 版本 {} 与预期版本 {expected_version} 不符",
                item.version
            ));
        }
        let name = format!("Dayleaf-{expected_version}-{suffix}");
        let payload_path = bundle.join(directory).join(name);
        let payload = std::fs::read(&payload_path)
            .map_err(|e| format!("无法读取 {}：{e}", payload_path.display()))?;
        verify_payload(&item, &payload, &key)
            .map_err(|e| format!("{} 校验失败：{e}", payload_path.display()))?;
    }
    Ok(())
}

struct Item {
    version: String,
    length: u64,
    signature: [u8; 64],
}

fn parse_public_key(base64: &str) -> Option<VerifyingKey> {
    let bytes: [u8; 32] = decode_base64(base64)?.try_into().ok()?;
    VerifyingKey::from_bytes(&bytes).ok()
}

fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in text.bytes().filter(|c| !c.is_ascii_whitespace()) {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return None,
        };
        acc = acc << 6 | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

fn signed_part<'a>(feed: &'a [u8], key: &VerifyingKey) -> Option<&'a [u8]> {
    const MARK: &[u8] = b"<!-- sparkle-signatures:";
    let at = feed.windows(MARK.len()).rposition(|w| w == MARK)?;
    let comment = std::str::from_utf8(&feed[at + MARK.len()..]).ok()?;
    let comment = &comment[..comment.find("-->")?];
    let field = |name: &str| {
        comment
            .lines()
            .filter_map(|line| line.trim().split_once(':'))
            .find(|(k, _)| k.trim() == name)
            .map(|(_, v)| v.trim())
    };
    let signature: [u8; 64] = decode_base64(field("edSignature")?)?.try_into().ok()?;
    let length: usize = field("length")?.parse().ok()?;
    let signed = feed.get(..length).filter(|_| length <= at)?;
    key.verify_strict(signed, &Signature::from_bytes(&signature))
        .ok()
        .map(|()| signed)
}

fn newest_for_installer(doc: &roxmltree::Document<'_>, installer: &str) -> Option<Item> {
    let items = doc.descendants().filter(|n| n.has_tag_name("item"));
    let parsed = items.filter_map(|node| {
        let text = |name: &str| {
            node.children()
                .find(|c| c.has_tag_name((SPARKLE, name)))
                .and_then(|c| c.text())
                .map(str::trim)
        };
        let version = text("shortVersionString").or_else(|| text("version"))?;
        let enclosure = node.children().find(|c| {
            c.has_tag_name("enclosure")
                && c.attribute((SPARKLE, "os")) == Some("windows")
                && c.attribute("arch") == Some("x86_64")
                && c.attribute("installer") == Some(installer)
        })?;
        let signature = enclosure.attribute((SPARKLE, "edSignature"))?;
        Some(Item {
            version: version.to_owned(),
            length: enclosure.attribute("length")?.parse().ok()?,
            signature: decode_base64(signature)?.try_into().ok()?,
        })
    });
    parsed.max_by(|a, b| dayleaf_config::compare_versions(&a.version, &b.version))
}

fn verify_payload(item: &Item, bytes: &[u8], key: &VerifyingKey) -> Result<(), String> {
    if bytes.len() as u64 != item.length {
        return Err(format!(
            "大小不对：应为 {} 字节，实际 {} 字节",
            item.length,
            bytes.len()
        ));
    }
    key.verify_strict(bytes, &Signature::from_bytes(&item.signature))
        .map_err(|_| "签名不对".to_owned())
}

#[cfg(test)]
mod tests {
    use ed25519_dalek::{Signer, SigningKey};

    use super::*;

    fn encode_base64(bytes: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let n = chunk.iter().fold(0u32, |acc, &b| acc << 8 | u32::from(b))
                << (8 * (3 - chunk.len()));
            for i in 0..4 {
                if i <= chunk.len() {
                    out.push(char::from(TABLE[(n >> (18 - 6 * i) & 63) as usize]));
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    fn sign_feed(xml: &str, key: &SigningKey) -> String {
        let sig = encode_base64(&key.sign(xml.as_bytes()).to_bytes());
        format!(
            "{xml}<!-- sparkle-signatures:\nedSignature: {sig}\nlength: {}\n-->\n",
            xml.len()
        )
    }

    #[test]
    fn verify_bundle_accepts_valid_appcasts_and_rejects_tampering() {
        let dir =
            std::env::temp_dir().join(format!("dayleaf-verify-updates-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("updates")).unwrap();
        std::fs::create_dir_all(dir.join("nsis")).unwrap();
        std::fs::create_dir_all(dir.join("msi")).unwrap();

        let key = SigningKey::from_bytes(&[9; 32]);
        let pub_b64 = encode_base64(key.verifying_key().as_bytes());
        let ver = "1.2.3";

        let nsis = b"fake-nsis";
        let msi = b"fake-msi-bytes";
        std::fs::write(
            dir.join(format!("nsis/Dayleaf-{ver}-windows-x64-setup.exe")),
            nsis,
        )
        .unwrap();
        std::fs::write(dir.join(format!("msi/Dayleaf-{ver}-windows-x64.msi")), msi).unwrap();
        let win_xml = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
             <rss version=\"2.0\" xmlns:sparkle=\"{SPARKLE}\"><channel><title>dayleaf</title>\
             <item><title>{ver}</title><sparkle:version>{ver}</sparkle:version>\
             <sparkle:shortVersionString>{ver}</sparkle:shortVersionString>\
             <enclosure url=\"https://example.com/n\" length=\"{}\" \
             type=\"application/octet-stream\" sparkle:os=\"windows\" arch=\"x86_64\" \
             installer=\"nsis\" sparkle:edSignature=\"{}\"/></item>\
             <item><title>{ver}</title><sparkle:version>{ver}</sparkle:version>\
             <sparkle:shortVersionString>{ver}</sparkle:shortVersionString>\
             <enclosure url=\"https://example.com/m\" length=\"{}\" \
             type=\"application/octet-stream\" sparkle:os=\"windows\" arch=\"x86_64\" \
             installer=\"msi\" sparkle:edSignature=\"{}\"/></item></channel></rss>\n",
            nsis.len(),
            encode_base64(&key.sign(nsis).to_bytes()),
            msi.len(),
            encode_base64(&key.sign(msi).to_bytes()),
        );
        std::fs::write(
            dir.join("updates/appcast-windows.xml"),
            sign_feed(&win_xml, &key),
        )
        .unwrap();
        verify_bundle(&dir, &pub_b64, ver).unwrap();

        // 篡改载荷后校验必须失败。
        std::fs::write(
            dir.join(format!("nsis/Dayleaf-{ver}-windows-x64-setup.exe")),
            b"tampered-bytes!!!!!",
        )
        .unwrap();
        assert!(verify_bundle(&dir, &pub_b64, ver).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
