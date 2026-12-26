//! 应用内更新的测试：通道列表、appcast 的读取、版本比较，以及下载、核对和替换（用 `file://`
//! 地址，不连网）。

use ed25519_dalek::{Signer, SigningKey};

use super::*;

/// 测试用的签名密钥。
fn signing_key() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

/// 标准 base64 编码（测试中生成 appcast 用）。
fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n =
            chunk.iter().fold(0u32, |acc, &b| acc << 8 | u32::from(b)) << (8 * (3 - chunk.len()));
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

/// 一项 appcast 条目的 XML。
fn item_xml(version: &str, arch: &str, url: &str, length: usize, signature: &str) -> String {
    format!(
        "<item><title>{version}</title><sparkle:version>{version}</sparkle:version>\
         <sparkle:shortVersionString>{version}</sparkle:shortVersionString>\
         <enclosure url=\"{url}\" length=\"{length}\" type=\"application/octet-stream\" \
         sparkle:os=\"{os}\" arch=\"{arch}\" sparkle:edSignature=\"{signature}\"/></item>",
        os = installer::OS,
    )
}

/// `path` 的 `file://` 地址：Windows 上为 `file:///C:/…`。
pub(super) fn file_url(path: &Path) -> String {
    let path = path.display().to_string().replace('\\', "/");
    if path.starts_with('/') {
        format!("file://{path}")
    } else {
        format!("file:///{path}")
    }
}

/// 有没有 `curl`：下载类的测试要用它，没有时跳过这些测试。
pub(super) fn has_curl() -> bool {
    crate::web::command("curl")
        .arg("--version")
        .output()
        .is_ok()
}

/// 整个 appcast。
fn appcast(items: &[String]) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<rss version=\"2.0\" \
         xmlns:sparkle=\"{SPARKLE}\"><channel><title>dayleaf</title>{}</channel></rss>\n",
        items.concat()
    )
}

/// 在 `feed` 末尾加上 Sparkle 格式的签名注释，用 `key` 签。
fn sign_feed(feed: &str, key: &SigningKey) -> String {
    let signature = encode_base64(&key.sign(feed.as_bytes()).to_bytes());
    format!(
        "{feed}<!-- sparkle-signatures:\nedSignature: {signature}\nlength: {}\n-->\n",
        feed.len()
    )
}

#[test]
fn the_newest_item_for_this_architecture_wins() {
    let sig = encode_base64(&[1; 64]);
    let xml = appcast(&[
        item_xml("0.1.9", "x86_64", "https://x/9", 10, &sig),
        item_xml("0.1.10", "x86_64", "https://x/10", 20, &sig),
        item_xml("0.2.0", "aarch64", "https://x/a", 30, &sig),
    ]);
    let item = newest(&xml, "x86_64").unwrap();
    assert_eq!(
        (item.version.as_str(), item.url.as_str(), item.length),
        ("0.1.10", "https://x/10", 20)
    );
    assert_eq!(item.signature, [1; 64]);
    assert_eq!(newest(&xml, "aarch64").unwrap().version, "0.2.0");
    assert_eq!(newest(&xml, "riscv64"), None);
    // 签名长度不对、没有 `sparkle:os`、不是 XML：都不算。
    let short = appcast(&[item_xml(
        "1.0.0",
        "x86_64",
        "https://x",
        1,
        &encode_base64(&[1; 8]),
    )]);
    assert_eq!(newest(&short, "x86_64"), None);
    let mac = appcast(&[item_xml("1.0.0", "x86_64", "https://x", 1, &sig)
        .replace(&format!(" sparkle:os=\"{}\"", installer::OS), "")]);
    assert_eq!(newest(&mac, "x86_64"), None);
    assert_eq!(newest("not xml", "x86_64"), None);
}

#[test]
fn installation_type_selects_its_own_payload() {
    let sig = encode_base64(&[1; 64]);
    let tagged = |version, kind, url| {
        item_xml(version, "x86_64", url, 42, &sig)
            .replace(" arch=", &format!(" installer=\"{kind}\" arch="))
    };
    let xml = appcast(&[
        tagged("1.2.3-beta.4", "nsis", "https://x/nsis-beta"),
        tagged("1.2.3", "nsis", "https://x/nsis-stable"),
        tagged("1.2.3", "msi", "https://x/msi"),
        tagged("9.9.9", "unknown", "https://x/unknown"),
    ]);
    assert_eq!(
        newest_for_installer(&xml, "x86_64", Some("nsis"))
            .unwrap()
            .url,
        "https://x/nsis-stable"
    );
    assert_eq!(
        newest_for_installer(&xml, "x86_64", Some("msi"))
            .unwrap()
            .url,
        "https://x/msi"
    );
    assert!(newest_for_installer(&xml, "aarch64", Some("msi")).is_none());
    assert!(newest_for_installer(&xml, "x86_64", Some("inno")).is_none());
}

/// appcast 的签名：签的是注释之前的内容；改动内容、换了密钥、没有签名都不认。
#[test]
fn feeds_must_carry_a_matching_signature() {
    let key = signing_key();
    let feed = appcast(&[item_xml(
        "1.0.0",
        "x86_64",
        "https://x",
        1,
        &encode_base64(&[1; 64]),
    )]);
    let signed = sign_feed(&feed, &key);
    let part = signed_part(signed.as_bytes(), &key.verifying_key()).unwrap();
    assert_eq!(part, feed.as_bytes());
    let tampered = signed.replace("1.0.0", "9.0.0");
    assert_eq!(signed_part(tampered.as_bytes(), &key.verifying_key()), None);
    let other = SigningKey::from_bytes(&[9; 32]).verifying_key();
    assert_eq!(signed_part(signed.as_bytes(), &other), None);
    assert_eq!(signed_part(feed.as_bytes(), &key.verifying_key()), None);
}

#[test]
fn channel_aware_update_offering_supports_beta_to_stable_downgrade() {
    use dayleaf_config::UpdateChannel::{Beta, Stable};

    assert!(offer_update("0.0.8", "0.1.0-beta.3", Stable));
    assert!(!offer_update("0.0.8", "0.1.0", Stable));
    assert!(!offer_update("0.0.8", "0.0.8", Stable));
    assert!(offer_update("0.1.0-beta.3", "0.0.8", Beta));
    assert!(offer_update("0.1.0", "0.1.0-beta.3", Beta));
    assert!(!offer_update("0.1.0-beta.2", "0.1.0-beta.3", Beta));
}
