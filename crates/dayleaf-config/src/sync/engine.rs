//! 内容寻址工作区同步引擎：
//! - 隔离 `.dayleaf/cache`、`.dayleaf/locks`、`.git`、`.DS_Store` 与云盘占位符；
//! - 检测跨平台仅大小写不同的路径冲突；
//! - 客户端端到端加密对象与目录清单后经 [`RemoteStore`] 原子交换；
//! - 基于最近本机基线对双端并发改动执行三方自动合并，交叉冲突另存冲突副本。
//!
//! The local files are read in `scan.rs`, and `round.rs` decides about every single path.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::config::SyncConflictPolicy;
use crate::files::write_atomic_bytes;
use crate::json::Json;

use super::e2ee::{decrypt_blob, encrypt_blob, hex_encode, hmac_sha256, sha256_hex};
use super::round::{Outcome, Round, Start};
use super::scan::{self, ScannedWorkspace};
use super::trash;

/// 远端清单中单文件的元数据快照。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestEntry {
    /// 对象寻址哈希（加密模式下为 keyed HMAC-SHA256，防止泄露明文哈希）。
    pub blob_hash: String,
    /// 明文大小（字节）。
    pub size: u64,
    /// 最近修改时间（Unix 秒）。
    pub modified_unix: u64,
}

/// 工作区同步清单（所有相对路径使用 NFC 归一化 POSIX 格式）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceManifest {
    /// 清单格式版本号。
    pub version: u32,
    /// 相对路径 -> 文件条目。
    pub files: BTreeMap<String, ManifestEntry>,
}

impl Default for WorkspaceManifest {
    fn default() -> Self {
        Self {
            version: 1,
            files: BTreeMap::new(),
        }
    }
}

impl WorkspaceManifest {
    pub(super) fn to_json_bytes(&self) -> Vec<u8> {
        let entries = self.files.iter().map(|(rel, e)| {
            (
                rel.clone(),
                Json::object([
                    ("blobHash", Json::String(e.blob_hash.clone())),
                    ("size", Json::Number(e.size as f64)),
                    ("modifiedUnix", Json::Number(e.modified_unix as f64)),
                ]),
            )
        });
        let root = Json::object([
            ("version", Json::Number(f64::from(self.version))),
            ("files", Json::Object(entries.collect())),
        ]);
        root.write(0).into_bytes()
    }

    pub(super) fn from_json_bytes(bytes: &[u8]) -> Result<Self, String> {
        let text = std::str::from_utf8(bytes)
            .map_err(|e| format!("Invalid UTF-8 in remote manifest: {e}"))?;
        let root = Json::parse(text).ok_or_else(|| "Invalid JSON in manifest".to_owned())?;
        let obj = root
            .as_object()
            .ok_or_else(|| "Manifest root is not an object".to_owned())?;
        let version = obj
            .get("version")
            .and_then(Json::as_number)
            .map_or(1, |v| v as u32);
        let mut files = BTreeMap::new();
        if let Some(map) = obj.get("files").and_then(Json::as_object) {
            for (rel, item) in map {
                if !is_safe_sync_rel(rel) {
                    return Err(format!("Unsafe sync manifest path: {rel:?}"));
                }
                let Some(item) = item.as_object() else {
                    continue;
                };
                let Some(blob_hash) = item.get("blobHash").and_then(Json::as_str) else {
                    continue;
                };
                if !is_valid_blob_hash(blob_hash) {
                    return Err(format!("Invalid sync blob hash for {rel:?}"));
                }
                let size = item.get("size").and_then(Json::as_number).unwrap_or(0.0) as u64;
                let modified_unix = item
                    .get("modifiedUnix")
                    .and_then(Json::as_number)
                    .unwrap_or(0.0) as u64;
                files.insert(
                    rel.clone(),
                    ManifestEntry {
                        blob_hash: blob_hash.to_owned(),
                        size,
                        modified_unix,
                    },
                );
            }
        }
        Ok(Self { version, files })
    }
}

/// 同步完成后返回的统计摘要。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SyncSummary {
    /// 上传至远端的新增或变更文件数。
    pub uploaded: usize,
    /// 从远端拉取到本地的文件数。
    pub downloaded: usize,
    /// 双端并发修改经三方无损自动合并的文件数。
    pub merged: usize,
    /// 本地随远端删除的文件数。
    pub deleted_local: usize,
    /// 远端随本地删除移除的条目数。
    pub deleted_remote: usize,
    /// 因交叉修改或策略设定而生成 `.sync-conflict-*` 副本的文件数。
    pub conflicts: usize,
    /// 扫描时跳过的云盘仅在线占位文件数。
    pub skipped_placeholders: usize,
    /// 发现的跨平台仅大小写不同的重名路径数量。
    pub case_collisions: Vec<String>,
    /// Files the server refused because of their size. Everything else was synced.
    pub oversized: Vec<String>,
    /// Files that could not be synced for a reason of their own: another program has them open,
    /// this system does not allow their name, or their contents are missing on the server.
    pub blocked: Vec<String>,
}

impl SyncSummary {
    /// Whether local files were changed, so that open views must reload.
    pub fn local_changed(&self) -> bool {
        self.downloaded + self.merged + self.deleted_local + self.conflicts > 0
    }

    /// Forgets what describes the files as they are now, not what was done to them.
    fn begin_round(&mut self) {
        self.oversized.clear();
        self.blocked.clear();
        self.case_collisions.clear();
        self.skipped_placeholders = 0;
    }
}

/// 远端对象读取结果（字节内容与可选 `ETag`）。
pub type RemoteObject = (Vec<u8>, Option<String>);

/// 统一远端对象存储契约（S3、WebDAV、无 `.git` GitHub、本地/内存测试存储共用）。
pub trait RemoteStore {
    /// 远端的稳定标识（地址与目录，不含凭据）：本机基线按它区分，换了同步目标时不会拿旧目标的
    /// 基线判断删除。返回空串时只按工作区目录区分。
    fn identity(&self) -> String {
        String::new()
    }

    /// 读取键 `key` 对应的字节与可选 `ETag`；不存在时返回 `Ok(None)`。
    ///
    /// # Errors
    /// 网络、权限或存储 I/O 错误时返回原因。
    fn get_object(&self, key: &str) -> Result<Option<RemoteObject>, String>;

    /// Small content-addressed uploads can skip a round trip on idempotent servers.
    fn direct_upload_limit(&self) -> u64 {
        0
    }

    /// Largest object the server takes, if known. Larger files are not even read for an upload.
    fn upload_limit(&self) -> u64 {
        u64::MAX
    }

    /// 键 `key` 是否已存在；默认读取整个对象判断，支持 `HEAD` 的后端应改写以省去下载。
    ///
    /// # Errors
    /// 网络、权限或存储 I/O 错误时返回原因。
    fn has_object(&self, key: &str) -> Result<bool, String> {
        Ok(self.get_object(key)?.is_some())
    }

    /// An error starting with [`TOO_LARGE`] skips the file instead of ending the sync.
    ///
    /// 写入键 `key`；当 `if_match` 为 `Some(etag)` 且远端版本已变化时应拒绝并发覆盖。
    ///
    /// # Errors
    /// 条件写冲突（以 [`REMOTE_CHANGED`] 开头）或传输失败时返回原因。
    fn put_object(
        &self,
        key: &str,
        data: &[u8],
        if_match: Option<&str>,
    ) -> Result<Option<String>, String>;

    /// 删除键 `key`（不存在时视为幂等成功）。
    ///
    /// # Errors
    /// 存储删除失败时返回原因。
    fn delete_object(&self, key: &str) -> Result<(), String>;
}

/// 进程内线程安全测试远端存储。
#[derive(Debug, Default)]
pub struct MemoryStore {
    objects: Mutex<BTreeMap<String, (Vec<u8>, String)>>,
}

impl RemoteStore for MemoryStore {
    fn get_object(&self, key: &str) -> Result<Option<(Vec<u8>, Option<String>)>, String> {
        let guard = self.objects.lock().unwrap_or_else(|e| e.into_inner());
        Ok(guard
            .get(key)
            .map(|(data, etag)| (data.clone(), Some(etag.clone()))))
    }

    fn put_object(
        &self,
        key: &str,
        data: &[u8],
        if_match: Option<&str>,
    ) -> Result<Option<String>, String> {
        let mut guard = self.objects.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(expected) = if_match {
            match guard.get(key) {
                Some((_, current)) if current == expected => {}
                Some(_) => {
                    return Err(format!("{REMOTE_CHANGED}: {key}"));
                }
                None => return Err(format!("{REMOTE_CHANGED}: {key} is gone")),
            }
        }
        let etag = sha256_hex(data);
        guard.insert(key.to_owned(), (data.to_vec(), etag.clone()));
        Ok(Some(etag))
    }

    fn delete_object(&self, key: &str) -> Result<(), String> {
        let mut guard = self.objects.lock().unwrap_or_else(|e| e.into_inner());
        guard.remove(key);
        Ok(())
    }
}

/// 基于本地目录的远端存储后端，供离线双端测试验证零明文与并发冲突处理。
#[derive(Debug, Clone)]
pub struct LocalDirStore {
    root: PathBuf,
}

impl LocalDirStore {
    /// 在 `root` 上创建本地对象存储适配器。
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn safe_path(&self, key: &str) -> Result<PathBuf, String> {
        if key.contains("..") || key.starts_with('/') || key.contains('\\') {
            return Err(format!("Unsafe remote key: {key}"));
        }
        Ok(self.root.join(key))
    }
}

impl RemoteStore for LocalDirStore {
    fn get_object(&self, key: &str) -> Result<Option<(Vec<u8>, Option<String>)>, String> {
        let path = self.safe_path(key)?;
        match dayleaf_backend::fs::read(&path) {
            Ok(bytes) => {
                let etag = sha256_hex(&bytes);
                Ok(Some((bytes, Some(etag))))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("Failed to read object {key}: {e}")),
        }
    }

    fn put_object(
        &self,
        key: &str,
        data: &[u8],
        if_match: Option<&str>,
    ) -> Result<Option<String>, String> {
        let path = self.safe_path(key)?;
        if let Some(expected) = if_match {
            let current = dayleaf_backend::fs::read(&path)
                .map_err(|e| format!("Failed reading {key} for if-match: {e}"))?;
            if sha256_hex(&current) != expected {
                return Err(format!("{REMOTE_CHANGED}: {key}"));
            }
        }
        write_atomic_bytes(&path, data).map_err(|e| format!("Failed writing object {key}: {e}"))?;
        Ok(Some(sha256_hex(data)))
    }

    fn delete_object(&self, key: &str) -> Result<(), String> {
        let path = self.safe_path(key)?;
        match dayleaf_backend::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("Failed deleting object {key}: {e}")),
        }
    }
}

/// 一轮同步的设置。
pub struct SyncOptions<'a> {
    /// 端到端加密的主密钥；`None` 表示不加密。
    pub key: Option<&'a [u8; 32]>,
    /// 双端都修改过同一文件时的处理方式。
    pub conflict_policy: SyncConflictPolicy,
    /// 移走已在其他设备删除的本地文件。应当移到回收站，让用户能找回。
    pub discard: &'a dyn Fn(&Path) -> std::io::Result<()>,
}

/// 对工作区 `root` 与 `remote` 执行一轮完整的内容寻址（可选 E2EE）三方同步。
///
/// 本机基线清单存放在工作区之外的 `state_dir/sync-state/`，绝不污染同步目录自身。
///
/// # Errors
/// 扫描工作区失败、密文认证失败、远端传输失败或条件写冲突时返回错误信息。
pub fn sync_workspace(
    root: &Path,
    state_dir: &Path,
    remote: &dyn RemoteStore,
    options: &SyncOptions<'_>,
) -> Result<SyncSummary, String> {
    let baseline = baseline_path(root, state_dir, &remote.identity());
    let mut summary = SyncSummary::default();
    sync_with_baseline(root, &baseline, remote, options, &mut summary)?;
    Ok(summary)
}

/// Rounds to try when a file or the remote changes while a sync is running.
const ATTEMPTS: usize = 4;

/// Runs [`sync_with_baseline`] again when a local file or the remote changed meanwhile, which is
/// ordinary with several devices and someone typing.
///
/// # Errors
/// 同 [`sync_workspace`]。
pub fn sync_with_retries(
    root: &Path,
    baseline_path: &Path,
    remote: &dyn RemoteStore,
    options: &SyncOptions<'_>,
    summary: &mut SyncSummary,
) -> Result<(), String> {
    let mut attempt = 1;
    loop {
        match sync_with_baseline(root, baseline_path, remote, options, summary) {
            Err(e) if attempt < ATTEMPTS && is_busy(&e) => attempt += 1,
            result => return result,
        }
    }
}

/// 同 [`sync_workspace`]，但由调用方指定基线文件。工作区绝对路径会变的平台（iOS 每次更新应用都会
/// 换容器目录）用它保持基线有效。
///
/// 统计累加到 `summary`：中途失败的一轮可能已经改写了部分文件，调用方重试时不能漏报它们。
///
/// # Errors
/// 同 [`sync_workspace`]。
pub fn sync_with_baseline(
    root: &Path,
    baseline_path: &Path,
    remote: &dyn RemoteStore,
    options: &SyncOptions<'_>,
    summary: &mut SyncSummary,
) -> Result<(), String> {
    let key = options.key;
    summary.begin_round();
    let scanned = scan::scan(root, key, summary)?;
    let starter = match dayleaf_backend::fs::read(baseline_path.with_file_name("starter.json")) {
        Ok(bytes) => WorkspaceManifest::from_json_bytes(&bytes)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => WorkspaceManifest::default(),
        Err(e) => return Err(format!("Failed reading local starter notes: {e}")),
    };

    let manifest_key = if key.is_some() {
        "manifest.enc"
    } else {
        "manifest.json"
    };
    let (remote_manifest, remote_etag) = match remote.get_object(manifest_key)? {
        Some((bytes, etag)) => {
            let plain = match key {
                Some(k) => decrypt_blob(k, &bytes)?,
                None => bytes,
            };
            (WorkspaceManifest::from_json_bytes(&plain)?, etag)
        }
        None => (WorkspaceManifest::default(), None),
    };

    let saved_baseline = load_baseline(baseline_path);
    let mut baseline = saved_baseline.clone();
    // The reply to the last upload may have been lost. Where the server has what was sent then, this
    // device had it too, and changes made since are not a conflict.
    let pending_path = baseline_path.with_extension("pending.json");
    for (rel, sent) in load_baseline(&pending_path).files {
        if (remote_manifest.files.get(&rel)).is_some_and(|e| e.blob_hash == sent.blob_hash) {
            baseline.files.insert(rel, sent);
        }
    }
    // 远端一个文件都没有（新建的存储桶、重建的服务器）时不能当作「远端删光了」，否则会清空本地：
    // 丢开基线，把本地文件当作新增重新上传。
    //
    // A last item purged from Recently Deleted must not be resurrected by another device. Had there
    // been notes as well, the list was lost, and the deleted items are uploaded too.
    let had_notes = !(baseline.files.keys()).all(|name| name.starts_with(trash::PREFIX));
    let remote_lost = remote_manifest.files.is_empty() && had_notes;
    if remote_lost || is_local_lost(&scanned, &baseline) {
        baseline.files.clear();
    }

    let mut round = Round::new(
        root,
        remote,
        options,
        summary,
        Start {
            scanned,
            starter,
            theirs: &remote_manifest,
            base: baseline,
        },
    );
    let result = round.run();
    let Outcome {
        manifest: next_manifest,
        baseline: next_baseline,
        reached,
    } = round.finish();
    // What was replaced so far is the common state of both sides now, even if the round fails.
    // Forgetting that would turn the next edit of such a file into a conflict.
    let save_reached = || {
        if reached != saved_baseline {
            // The error that ended the round matters more, and an old baseline is still correct.
            let _ = write_atomic_bytes(baseline_path, &reached.to_json_bytes());
        }
    };
    if let Err(error) = result {
        save_reached();
        return Err(error);
    }

    let manifest_changed = next_manifest != remote_manifest || remote_etag.is_none();
    if manifest_changed {
        write_atomic_bytes(&pending_path, &next_baseline.to_json_bytes())
            .map_err(|e| format!("Failed saving local sync state: {e}"))?;
        let plain = next_manifest.to_json_bytes();
        let payload = match key {
            Some(k) => encrypt_blob(k, &plain)?,
            None => plain,
        };
        if let Err(error) = remote.put_object(manifest_key, &payload, remote_etag.as_deref()) {
            save_reached();
            return Err(error);
        }
    }

    if next_baseline != saved_baseline || !baseline_path.is_file() {
        write_atomic_bytes(baseline_path, &next_baseline.to_json_bytes())
            .map_err(|e| format!("Failed saving local sync baseline: {e}"))?;
    }
    if manifest_changed {
        // Harmless if it stays: it only counts where the server still has the same contents.
        let _ = dayleaf_backend::fs::remove_file(&pending_path);
    }
    Ok(())
}

/// Whether the local folder was emptied or replaced rather than edited: nothing of what was synced
/// is left, neither under its name nor under another one. Taking that for deletions would empty the
/// server and then every other device. A single note is more likely to have been deleted.
fn is_local_lost(scanned: &ScannedWorkspace, baseline: &WorkspaceManifest) -> bool {
    let synced: Vec<_> = (baseline.files.iter())
        .filter(|(rel, _)| !rel.starts_with(trash::PREFIX) && scan::marked_folder(rel).is_none())
        .collect();
    if synced.len() < 2 || !scanned.skipped.is_empty() {
        return false;
    }
    let hashes: HashSet<_> = (scanned.files.values())
        .map(|item| item.entry.blob_hash.as_str())
        .collect();
    !synced.iter().any(|(rel, entry)| {
        scanned.files.contains_key(*rel) || hashes.contains(entry.blob_hash.as_str())
    })
}

/// 本机基线清单的路径：工作区目录和远端标识共同决定。
pub fn baseline_path(root: &Path, state_dir: &Path, identity: &str) -> PathBuf {
    let mut id = root.to_string_lossy().into_owned();
    if !identity.is_empty() {
        id.push('\0');
        id.push_str(identity);
    }
    state_dir
        .join("sync-state")
        .join(format!("{}.json", sha256_hex(id.as_bytes())))
}

/// 同步期间本地文件又被修改时错误信息的开头；调用方据此立即重试。
pub const LOCAL_CHANGED: &str = "Local file changed during sync";

/// Start of the error with which a [`RemoteStore`] refuses a write because another device was faster.
pub const REMOTE_CHANGED: &str = "Remote changed during sync";

/// Whether `error` only means that something changed meanwhile, so that trying again helps.
pub fn is_busy(error: &str) -> bool {
    error.starts_with(LOCAL_CHANGED) || error.starts_with(REMOTE_CHANGED)
}

/// Start of the error with which a [`RemoteStore`] refuses a single file because of its size.
pub const TOO_LARGE: &str = "Too large for the server";

pub(super) fn content_hash(key: Option<&[u8; 32]>, bytes: &[u8]) -> String {
    match key {
        Some(k) => hex_encode(&hmac_sha256(k, bytes)),
        None => sha256_hex(bytes),
    }
}

pub(super) fn build_local_entry(
    key: Option<&[u8; 32]>,
    bytes: &[u8],
    modified_unix: u64,
) -> ManifestEntry {
    ManifestEntry {
        blob_hash: content_hash(key, bytes),
        size: bytes.len() as u64,
        modified_unix,
    }
}

/// 校验远端同步清单中的相对路径，阻止绝对路径、反斜杠、驱动器前缀、`..` 越界以及 `.git`/`.dayleaf/cache`/`.dayleaf/locks`。
pub(super) fn is_safe_sync_rel(rel: &str) -> bool {
    if rel.is_empty() || rel.starts_with('/') || rel.ends_with('/') || rel.contains(['\\', '\0']) {
        return false;
    }
    let mut parts = rel.split('/');
    let Some(first) = parts.next() else {
        return false;
    };
    let valid_part = |part: &str| {
        !part.is_empty()
            && part != "."
            && part != ".."
            && !part.contains(':')
            && !part.eq_ignore_ascii_case(".git")
    };
    if !valid_part(first) {
        return false;
    }
    let second = parts.next();
    if let Some(second) = second {
        if !valid_part(second) {
            return false;
        }
        if first.eq_ignore_ascii_case(".dayleaf")
            && (second.eq_ignore_ascii_case("cache") || second.eq_ignore_ascii_case("locks"))
        {
            return false;
        }
    }
    parts.all(valid_part)
}

/// 校验内容寻址对象哈希是否为标准 64 位十六进制 SHA-256 / HMAC-SHA256 摘要。
fn is_valid_blob_hash(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(super) fn object_key(blob_hash: &str, encrypted: bool) -> Result<String, String> {
    if !is_valid_blob_hash(blob_hash) {
        return Err("Invalid remote blob hash.".to_owned());
    }
    Ok(if encrypted {
        format!("objects/{blob_hash}.enc")
    } else {
        format!("objects/{blob_hash}.bin")
    })
}

fn load_baseline(path: &Path) -> WorkspaceManifest {
    let Ok(bytes) = dayleaf_backend::fs::read(path) else {
        return WorkspaceManifest::default();
    };
    WorkspaceManifest::from_json_bytes(&bytes).unwrap_or_default()
}
