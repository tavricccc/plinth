//! 扩展最小权限模型、风险评级与规范化权限哈希。

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::manifest::{ConfigurationSchema, Manifest, Tier};

/// 扩展的风险评级。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RiskLevel {
    /// 纯声明式数据，无任何外部权限。
    Low,
    /// 包含包内脚本但未申请高危外部权限。
    Medium,
    /// 申请了网络、文档读写、工作区或剪贴板权限。
    High,
    /// 申请了外部进程执行权限。
    Critical,
}

/// 文档访问权限级别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DocumentPermission {
    /// 仅读取当前文档内容与选区。
    Read,
    /// 允许通过单步撤销事务修改当前文档。
    Write,
}

/// 工作区访问权限级别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkspacePermission {
    /// 仅读取打开的工作区目录内容。
    Read,
}

/// `[permissions]` 最小权限白名单声明。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Permissions {
    /// 当前文档访问权限。
    #[serde(default)]
    pub document: Option<DocumentPermission>,
    /// 工作区访问权限。
    #[serde(default)]
    pub workspace: Option<WorkspacePermission>,
    /// 剪贴板读写权限。
    #[serde(default)]
    pub clipboard: Option<bool>,
    /// 允许宿主代发网络请求的精确 `https://host[:port]` 或 `{config.<key>}` 白名单。
    #[serde(default)]
    pub network: Vec<String>,
    /// 允许执行的精确命令名白名单。
    #[serde(default)]
    pub process: Vec<String>,
}

impl Permissions {
    /// 判断权限表是否未声明任何实际权限。
    pub fn is_empty(&self) -> bool {
        self.document.is_none()
            && self.workspace.is_none()
            && self.clipboard != Some(true)
            && self.network.is_empty()
            && self.process.is_empty()
    }
}

/// 校验 `[permissions]` 声明合法性；若有配置引用则联动校验 `{config.<key>}`。
///
/// # Errors
///
/// 当 L0 扩展声明权限、或出现通配符/非法 URL/非法命令名时返回错误列表。
pub fn validate_permissions(
    manifest: &Manifest,
    configuration: Option<&ConfigurationSchema>,
) -> Vec<String> {
    let mut errors = Vec::new();
    let Some(perms) = &manifest.permissions else {
        return errors;
    };
    if !manifest.contributes.has_l1() {
        errors.push("permissions: L0 extensions must omit [permissions]".to_owned());
        return errors;
    }
    if manifest.tier() == Tier::L0 {
        errors.push("permissions: L0 extensions cannot declare permissions".to_owned());
    }

    let static_hosts: Vec<&str> = perms
        .network
        .iter()
        .filter(|item| !item.starts_with("{config."))
        .map(String::as_str)
        .collect();

    for entry in &perms.network {
        if let Some(rest) = entry.strip_prefix("{config.")
            && let Some(key) = rest.strip_suffix('}')
        {
            let Some(schema) = configuration else {
                errors.push(format!(
                    "permissions.network: `{entry}` requires [contributes.configuration]"
                ));
                continue;
            };
            let Some(prop) = schema.properties.get(key) else {
                errors.push(format!(
                    "permissions.network: `{entry}` references unknown config `{key}`"
                ));
                continue;
            };
            if let Some(default) = &prop.default {
                match default.as_str() {
                    Some("") => {}
                    Some(url) if is_valid_https_origin(url) && static_hosts.contains(&url) => {}
                    Some(url) => errors.push(format!(
                        "permissions.network: default `{url}` for `{key}` must be empty or listed in static permissions.network"
                    )),
                    None => errors.push(format!(
                        "permissions.network: default for `{key}` must be a string"
                    )),
                }
            }
            continue;
        }
        if !is_valid_https_origin(entry) {
            errors.push(format!(
                "permissions.network: `{entry}` must be an exact `https://host[:port]` origin without wildcards or paths"
            ));
        }
    }

    for cmd in &perms.process {
        if !is_valid_process_name(cmd) {
            errors.push(format!(
                "permissions.process: `{cmd}` must be a plain command name without path separators or wildcards"
            ));
        }
    }
    errors
}

/// 判断网络权限项是否为合法的精确 `https://host[:port]` 源。
pub fn is_valid_https_origin(origin: &str) -> bool {
    let Some(authority) = origin.strip_prefix("https://") else {
        return false;
    };
    if authority.is_empty()
        || authority.bytes().any(|b| b <= 0x20 || b == 0x7f)
        || authority.contains(['/', '?', '#', '*', '@', '\\', '%'])
        || authority.starts_with('.')
        || authority.ends_with('.')
    {
        return false;
    }
    let (host, port) = if let Some(rest) = authority.strip_prefix('[') {
        let Some((ipv6, tail)) = rest.split_once(']') else {
            return false;
        };
        if ipv6.parse::<std::net::Ipv6Addr>().is_err() {
            return false;
        }
        let port = if tail.is_empty() {
            None
        } else if let Some(p) = tail.strip_prefix(':') {
            Some(p)
        } else {
            return false;
        };
        (ipv6, port)
    } else {
        let (host, port) = match authority.split_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (authority, None),
        };
        if host.is_empty()
            || host.contains(':')
            || host.split('.').any(|label| {
                label.is_empty()
                    || label.starts_with('-')
                    || label.ends_with('-')
                    || !label
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
        {
            return false;
        }
        (host, port)
    };
    if host.is_empty() {
        return false;
    }
    if let Some(port) = port {
        let Ok(num) = port.parse::<u16>() else {
            return false;
        };
        if num == 0 || (port.len() > 1 && port.starts_with('0')) {
            return false;
        }
    }
    true
}

/// 判断外部命令名是否为纯命令名（不含路径分隔符、通配符或空白）。
pub fn is_valid_process_name(cmd: &str) -> bool {
    !cmd.is_empty()
        && !cmd.contains(['/', '\\', '*', '?', '\0'])
        && !cmd.chars().any(char::is_whitespace)
}

/// 根据清单及脚本存在情况推导扩展的风险评级。
pub fn risk_level(manifest: &Manifest, has_scripts: bool) -> RiskLevel {
    let Some(perms) = &manifest.permissions else {
        return if has_scripts {
            RiskLevel::Medium
        } else {
            RiskLevel::Low
        };
    };
    if !perms.process.is_empty() {
        RiskLevel::Critical
    } else if perms.document.is_some()
        || perms.workspace.is_some()
        || perms.clipboard == Some(true)
        || !perms.network.is_empty()
    {
        RiskLevel::High
    } else if has_scripts {
        RiskLevel::Medium
    } else {
        RiskLevel::Low
    }
}

/// 计算权限集合的确定性 SHA-256 指纹（小写十六进制），用于授权快照与提权检测。
pub fn permissions_hash(perms: Option<&Permissions>) -> String {
    let mut normalized = perms.cloned().unwrap_or_default();
    normalized.network.sort();
    normalized.network.dedup();
    normalized.process.sort();
    normalized.process.dedup();
    if normalized.clipboard == Some(false) {
        normalized.clipboard = None;
    }
    let bytes = serde_json::to_vec(&normalized).unwrap_or_default();
    sha256_hex(&bytes)
}

/// 判断权限是否从 `old` 扩大到了 `new`（新增项或文档权限从读升级到写）。
pub fn permissions_expanded(old: Option<&Permissions>, new: Option<&Permissions>) -> bool {
    let old = old.cloned().unwrap_or_default();
    let new = new.cloned().unwrap_or_default();
    if new.document > old.document {
        return true;
    }
    if new.workspace > old.workspace {
        return true;
    }
    if new.clipboard == Some(true) && old.clipboard != Some(true) {
        return true;
    }
    if new.network.iter().any(|h| !old.network.contains(h)) {
        return true;
    }
    if new.process.iter().any(|p| !old.process.contains(p)) {
        return true;
    }
    false
}

/// 计算字节切片的 SHA-256 小写十六进制摘要。
pub fn sha256_hex(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
