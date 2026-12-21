//! 内容寻址工作区同步引擎：
//! - 隔离 `.plinth/cache`、`.plinth/locks`、`.git`、`.DS_Store` 与云盘占位符；
//! - 检测跨平台仅大小写不同的路径冲突；
//! - 客户端端到端加密对象与目录清单后经 [`RemoteStore`] 原子交换；
//! - 基于最近本机基线对双端并发改动执行三方自动合并，交叉冲突另存冲突副本。

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use plinth_core::diff::{Merge3Result, merge3};
use unicode_normalization::UnicodeNormalization;

use crate::config::SyncConflictPolicy;
use crate::files::write_atomic_bytes;
use crate::json::Json;

use super::e2ee::{decrypt_blob, encrypt_blob, hex_encode, hmac_sha256, sha256_hex};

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
    /// 条件写冲突或传输失败时返回原因。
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
                    return Err(format!("ETag mismatch writing {key}"));
                }
                None => return Err(format!("Missing target for conditional write {key}")),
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
        match plinth_backend::fs::read(&path) {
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
            let current = plinth_backend::fs::read(&path)
                .map_err(|e| format!("Failed reading {key} for if-match: {e}"))?;
            if sha256_hex(&current) != expected {
                return Err(format!("Remote manifest changed concurrently on {key}"));
            }
        }
        write_atomic_bytes(&path, data).map_err(|e| format!("Failed writing object {key}: {e}"))?;
        Ok(Some(sha256_hex(data)))
    }

    fn delete_object(&self, key: &str) -> Result<(), String> {
        let path = self.safe_path(key)?;
        match plinth_backend::fs::remove_file(&path) {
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
    let &SyncOptions {
        key,
        conflict_policy,
        discard,
    } = options;
    summary.oversized.clear();
    let scanned = scan_local_workspace(root, key, summary)?;
    let starter = match plinth_backend::fs::read(baseline_path.with_file_name("starter.json")) {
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
    // 远端一个文件都没有（新建的存储桶、重建的服务器）时不能当作「远端删光了」，否则会清空本地：
    // 丢开基线，把本地文件当作新增重新上传。
    let mut baseline = load_baseline(baseline_path);
    if remote_manifest.files.is_empty() {
        // A last item purged from Recently Deleted must not be resurrected by another device. Had
        // there been notes as well, the list was lost, and the deleted items are uploaded too.
        let only_trash = (baseline.files.keys()).all(|name| name.starts_with(super::trash::PREFIX));
        if !only_trash {
            baseline.files.clear();
        }
    }
    let trashed: HashMap<_, _> = remote_manifest
        .files
        .iter()
        .filter_map(|(name, entry)| {
            let (_, original) = name.strip_prefix(super::trash::PREFIX)?.split_once('/')?;
            Some(((original, entry.blob_hash.as_str()), name))
        })
        .collect();

    let mut all_paths: BTreeSet<String> = BTreeSet::new();
    all_paths.extend(scanned.files.keys().cloned());
    all_paths.extend(remote_manifest.files.keys().cloned());
    all_paths.extend(baseline.files.keys().cloned());

    let mut next_manifest = WorkspaceManifest::default();
    // 本轮没有处理的路径在基线里保持原样，等内容可读时再比较。
    let mut untouched = Vec::new();
    // Folders that lost something to another device, and go too if nothing is left in them.
    let mut emptied = BTreeSet::new();
    let mut uploaded_blobs: HashSet<_> = remote_manifest
        .files
        .values()
        .map(|entry| entry.blob_hash.clone())
        .collect();

    for rel in all_paths {
        let local_item = scanned.files.get(&rel);
        let remote_entry = remote_manifest.files.get(&rel);
        let base_entry = baseline.files.get(&rel);

        if scanned.is_skipped(&rel) {
            if let Some(entry) = remote_entry {
                next_manifest.files.insert(rel.clone(), entry.clone());
            }
            untouched.push((rel, base_entry.cloned()));
            continue;
        }

        let local_hash = local_item.map(|i| i.entry.blob_hash.as_str());
        let remote_hash = remote_entry.map(|e| e.blob_hash.as_str());
        let base_hash = base_entry.map(|e| e.blob_hash.as_str());

        if local_hash == remote_hash {
            // 沿用远端的修改时间：只有时间不同不值得重写清单。
            if let Some(entry) = remote_entry {
                next_manifest.files.insert(rel, entry.clone());
            }
            continue;
        }

        if let Some(folder) = marked_folder(&rel) {
            if local_hash != base_hash {
                if let Some(local) = local_item {
                    let empty = || Ok(Vec::new());
                    upload_blob_if_needed(remote, key, &local.entry, &mut uploaded_blobs, empty)?;
                    next_manifest.files.insert(rel, local.entry.clone());
                }
            } else if let Some(entry) = remote_entry {
                let path = join_rel(root, folder);
                if !plinth_backend::fs::is_dir(&path) {
                    plinth_backend::fs::create_dir_all(&path)
                        .map_err(|e| format!("Failed creating {}: {e}", path.display()))?;
                    summary.downloaded += 1;
                }
                next_manifest.files.insert(rel, entry.clone());
            } else {
                emptied.insert(folder.to_owned());
            }
            continue;
        }

        // A pristine example has no user edits. A real note at the same path wins,
        // but the on-disk content must still match our scan before replacing it.
        let original = rel
            .strip_prefix(super::trash::PREFIX)
            .and_then(|path| path.split_once('/'))
            .map_or(rel.as_str(), |(_, original)| original);
        let example = base_entry.is_none()
            && local_hash.is_some()
            && local_hash == starter.files.get(original).map(|e| e.blob_hash.as_str());
        if example && remote_entry.is_none() {
            continue;
        }
        let local_changed = !example && local_hash != base_hash;
        let remote_changed = remote_hash != base_hash;

        if local_changed && !remote_changed {
            // 仅本地新增或修改（包括删除）。
            if let Some(local) = local_item {
                if upload_local(remote, key, &rel, local, &mut uploaded_blobs)? {
                    next_manifest.files.insert(rel, local.entry.clone());
                    summary.uploaded += 1;
                } else {
                    // The server keeps what it has, and this device still counts as changed.
                    if let Some(entry) = remote_entry {
                        next_manifest.files.insert(rel.clone(), entry.clone());
                    }
                    summary.oversized.push(rel.clone());
                    untouched.push((rel, base_entry.cloned()));
                }
            } else {
                summary.deleted_remote += 1;
            }
        } else if !local_changed && remote_changed {
            // 仅远端新增或修改（包括删除）。
            if let Some(rem) = remote_entry {
                let bytes = fetch_remote_blob(remote, key, &rem.blob_hash)?;
                ensure_local_unchanged(root, key, &rel, local_item)?;
                write_local_synced_file(root, &rel, &bytes)?;
                next_manifest.files.insert(rel, rem.clone());
                summary.downloaded += 1;
            } else if let Some(local) = local_item {
                ensure_local_unchanged(root, key, &rel, local_item)?;
                let archived = trashed
                    .get(&(rel.as_str(), local.entry.blob_hash.as_str()))
                    .is_some_and(|path| plinth_backend::fs::is_file(join_rel(root, path)));
                if rel.starts_with(super::trash::PREFIX) || archived {
                    plinth_backend::fs::remove_file(&local.abs_path)
                } else {
                    discard(&local.abs_path)
                }
                .map_err(|e| format!("Failed removing {}: {e}", local.abs_path.display()))?;
                if let Some((folder, _)) = rel.rsplit_once('/') {
                    emptied.insert(folder.to_owned());
                }
                summary.deleted_local += 1;
            }
        } else {
            // 双端均发生变化：根据本地/远端内容决定是否可三方自动合并或生成冲突副本。
            match (local_item, remote_entry) {
                (Some(local), Some(rem)) => {
                    let remote_bytes = fetch_remote_blob(remote, key, &rem.blob_hash)?;
                    let local_bytes = read_scanned(key, &rel, local)?;
                    if conflict_policy == SyncConflictPolicy::AutoMerge
                        && let Some(base_b) = base_hash
                        && let Ok(base_bytes) = fetch_remote_blob(remote, key, base_b)
                        && let (Ok(base_str), Ok(ours_str), Ok(theirs_str)) = (
                            std::str::from_utf8(&base_bytes),
                            std::str::from_utf8(&local_bytes),
                            std::str::from_utf8(&remote_bytes),
                        )
                        && let Merge3Result::Clean(merged) = merge3(base_str, ours_str, theirs_str)
                    {
                        let merged_bytes = merged.into_bytes();
                        ensure_local_unchanged(root, key, &rel, local_item)?;
                        write_local_synced_file(root, &rel, &merged_bytes)?;
                        let entry = build_local_entry(key, &merged_bytes, rem.modified_unix);
                        let read = || Ok(merged_bytes);
                        if upload_blob_if_needed(remote, key, &entry, &mut uploaded_blobs, read)? {
                            next_manifest.files.insert(rel, entry);
                        } else {
                            summary.oversized.push(rel.clone());
                            next_manifest.files.insert(rel, rem.clone());
                        }
                        summary.merged += 1;
                        continue;
                    }
                    // 存在不可无损合并的交叉冲突：本地另存冲突副本，工作路径写回远端最新版本以免丢任何一方。
                    ensure_local_unchanged(root, key, &rel, local_item)?;
                    let copy = write_sync_conflict_copy(root, &rel, &local_bytes)?;
                    write_local_synced_file(root, &rel, &remote_bytes)?;
                    next_manifest.files.insert(rel, rem.clone());
                    // The other devices need the second version as well, to let the user choose.
                    let entry = build_local_entry(key, &local_bytes, local.entry.modified_unix);
                    let read = || Ok(local_bytes);
                    if upload_blob_if_needed(remote, key, &entry, &mut uploaded_blobs, read)? {
                        next_manifest.files.insert(copy, entry);
                    } else {
                        summary.oversized.push(copy);
                    }
                    summary.conflicts += 1;
                }
                (Some(local), None) => {
                    // 远端删除但本地有未同步新改动：保留并重传本地版本，不静默删文件。
                    if upload_local(remote, key, &rel, local, &mut uploaded_blobs)? {
                        next_manifest.files.insert(rel, local.entry.clone());
                        summary.uploaded += 1;
                    } else {
                        summary.oversized.push(rel.clone());
                        untouched.push((rel, base_entry.cloned()));
                    }
                }
                (None, Some(rem)) => {
                    // 本地已删但远端有新改动：拉回远端新版本以免丢改动。
                    let remote_bytes = fetch_remote_blob(remote, key, &rem.blob_hash)?;
                    ensure_local_unchanged(root, key, &rel, None)?;
                    write_local_synced_file(root, &rel, &remote_bytes)?;
                    next_manifest.files.insert(rel, rem.clone());
                    summary.downloaded += 1;
                }
                (None, None) => {}
            }
        }
    }

    for folder in &emptied {
        remove_emptied_folder(root, folder, &next_manifest);
    }

    let manifest_changed = next_manifest != remote_manifest || remote_etag.is_none();
    if manifest_changed {
        let plain = next_manifest.to_json_bytes();
        let payload = match key {
            Some(k) => encrypt_blob(k, &plain)?,
            None => plain,
        };
        remote.put_object(manifest_key, &payload, remote_etag.as_deref())?;
    }

    let mut next_baseline = next_manifest;
    for (rel, entry) in untouched {
        match entry {
            Some(entry) => next_baseline.files.insert(rel, entry),
            None => next_baseline.files.remove(&rel),
        };
    }
    if !remote_manifest.files.is_empty() && next_baseline == baseline && baseline_path.is_file() {
        return Ok(());
    }
    write_atomic_bytes(baseline_path, &next_baseline.to_json_bytes())
        .map_err(|e| format!("Failed saving local sync baseline: {e}"))
}

/// 本机基线清单的路径：工作区目录和远端标识共同决定。
fn baseline_path(root: &Path, state_dir: &Path, identity: &str) -> PathBuf {
    let mut id = root.to_string_lossy().into_owned();
    if !identity.is_empty() {
        id.push('\0');
        id.push_str(identity);
    }
    state_dir
        .join("sync-state")
        .join(format!("{}.json", sha256_hex(id.as_bytes())))
}

/// 改写本地文件之前确认它仍是扫描时的内容：传输期间用户可能正在保存，直接覆盖会丢掉这次改动。
///
/// # Errors
/// 内容已变化时返回错误，整轮同步中止；下一轮从新的内容重新比较。
fn ensure_local_unchanged(
    root: &Path,
    key: Option<&[u8; 32]>,
    rel: &str,
    scanned: Option<&LocalScanned>,
) -> Result<(), String> {
    let path = scanned.map_or_else(|| join_rel(root, rel), |item| item.abs_path.clone());
    let current = match plinth_backend::fs::read(&path) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("Failed reading {}: {e}", path.display())),
    };
    let current_hash = current.map(|bytes| content_hash(key, &bytes));
    if current_hash.as_deref() == scanned.map(|item| item.entry.blob_hash.as_str()) {
        Ok(())
    } else {
        Err(format!("{LOCAL_CHANGED}: {rel}"))
    }
}

/// 重新读取扫描过的文件。扫描只留下哈希，整个工作区的内容（例如上百张照片）不会同时占用内存。
///
/// # Errors
/// 读取失败，或内容在扫描之后又有变化。
fn read_scanned(key: Option<&[u8; 32]>, rel: &str, item: &LocalScanned) -> Result<Vec<u8>, String> {
    match plinth_backend::fs::read(&item.abs_path) {
        Ok(bytes) if content_hash(key, &bytes) == item.entry.blob_hash => Ok(bytes),
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("Failed reading {}: {e}", item.abs_path.display()))
        }
        _ => Err(format!("{LOCAL_CHANGED}: {rel}")),
    }
}

/// 同步期间本地文件又被修改时错误信息的开头；调用方据此立即重试。
pub const LOCAL_CHANGED: &str = "Local file changed during sync";

/// Start of the error with which a [`RemoteStore`] refuses a single file because of its size.
pub const TOO_LARGE: &str = "Too large for the server";

/// Stands for an empty folder in the manifest, which only lists files. It is never written to disk.
const FOLDER_MARK: &str = ".plinth-folder";

/// The folder that the manifest entry `rel` stands for.
fn marked_folder(rel: &str) -> Option<&str> {
    rel.strip_suffix(FOLDER_MARK)?.strip_suffix('/')
}

/// Whether an empty folder at `rel` is worth syncing: everything but Plinth's own folders. Those of
/// a deleted folder count, or it would come back incomplete.
fn keeps_empty_folder(rel: &str) -> bool {
    match rel.strip_prefix(super::trash::PREFIX) {
        Some(item) => item.contains('/'),
        None => !rel.is_empty() && rel != ".plinth" && !rel.starts_with(".plinth/"),
    }
}

/// Removes `folder` and the folders around it as long as they are empty and gone from the vault.
fn remove_emptied_folder(root: &Path, folder: &str, manifest: &WorkspaceManifest) {
    let mut folder = Some(folder);
    while let Some(rel) = folder {
        let inside = format!("{rel}/");
        let next = manifest.files.range(inside.clone()..).next();
        if next.is_some_and(|(name, _)| name.starts_with(&inside)) {
            return;
        }
        let path = join_rel(root, rel);
        let Ok(entries) = plinth_backend::fs::read_dir(&path) else {
            return;
        };
        let names: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
        let is_junk = |path: &PathBuf| {
            let name = path.file_name().and_then(|name| name.to_str());
            name.is_some_and(|name| matches!(name, ".DS_Store" | "Thumbs.db" | FOLDER_MARK))
        };
        if !names.iter().all(is_junk) {
            return;
        }
        for junk in &names {
            let _ = plinth_backend::fs::remove_file(junk);
        }
        // Fails if something was put there meanwhile, which then stays.
        if std::fs::remove_dir(&path).is_err() {
            return;
        }
        folder = rel.rsplit_once('/').map(|(parent, _)| parent);
    }
}

fn join_rel(root: &Path, rel: &str) -> PathBuf {
    rel.split('/')
        .fold(root.to_path_buf(), |acc, part| acc.join(part))
}

struct LocalScanned {
    abs_path: PathBuf,
    entry: ManifestEntry,
}

#[derive(Default)]
struct ScannedWorkspace {
    files: BTreeMap<String, LocalScanned>,
    /// 存在但这一轮读不到内容的文件或目录：云盘占位符、仅大小写不同的重名。它们不是被删除了。
    skipped: BTreeSet<String>,
    lower_seen: HashMap<String, String>,
}

impl ScannedWorkspace {
    /// `rel` 自身或它所在的某一级目录是否被跳过。
    fn is_skipped(&self, rel: &str) -> bool {
        self.skipped.contains(rel)
            || rel
                .match_indices('/')
                .any(|(at, _)| self.skipped.contains(&rel[..at]))
    }
}

fn scan_local_workspace(
    root: &Path,
    key: Option<&[u8; 32]>,
    summary: &mut SyncSummary,
) -> Result<ScannedWorkspace, String> {
    let mut scanned = ScannedWorkspace::default();
    walk_sync_dir(root, "", key, &mut scanned, summary)?;
    Ok(scanned)
}

fn walk_sync_dir(
    dir: &Path,
    prefix: &str,
    key: Option<&[u8; 32]>,
    out: &mut ScannedWorkspace,
    summary: &mut SyncSummary,
) -> Result<(), String> {
    let rd = plinth_backend::fs::read_dir(dir)
        .map_err(|e| format!("Failed reading {}: {e}", dir.display()))?;
    let mut empty = true;
    for entry in rd {
        // 读不到的文件不能当作不存在，否则会被当成本地删除而从远端移除。
        let entry = entry.map_err(|e| format!("Failed reading {}: {e}", dir.display()))?;
        let path = entry.path();
        let meta = match plinth_backend::fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("Failed reading {}: {e}", path.display())),
        };
        if meta.is_symlink() {
            empty = false;
            continue;
        }
        let raw_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if should_ignore_entry(prefix, raw_name) {
            continue;
        }
        empty = false;
        let name_nfc: String = raw_name.nfc().collect();
        let rel = if prefix.is_empty() {
            name_nfc
        } else {
            format!("{prefix}/{name_nfc}")
        };
        if meta.cloud_placeholder {
            summary.skipped_placeholders += 1;
            out.skipped.insert(rel);
            continue;
        }
        if meta.is_dir() {
            walk_sync_dir(&path, &rel, key, out, summary)?;
        } else if meta.is_file() {
            let lower = rel.to_ascii_lowercase();
            if let Some(first) = out.lower_seen.get(&lower)
                && first != &rel
            {
                summary.case_collisions.push(format!("{first} <-> {rel}"));
                out.skipped.insert(rel);
                continue;
            }
            out.lower_seen.insert(lower, rel.clone());
            let bytes = match plinth_backend::fs::read(&path) {
                Ok(bytes) => bytes,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(format!("Failed reading {}: {e}", path.display())),
            };
            let modified_unix = meta.modified.map_or(0, |s| s.secs.max(0) as u64);
            let entry = build_local_entry(key, &bytes, modified_unix);
            out.files.insert(
                rel,
                LocalScanned {
                    abs_path: path,
                    entry,
                },
            );
        }
    }
    if empty && keeps_empty_folder(prefix) {
        let mark = LocalScanned {
            abs_path: dir.join(FOLDER_MARK),
            entry: build_local_entry(key, &[], 0),
        };
        out.files.insert(format!("{prefix}/{FOLDER_MARK}"), mark);
    }
    Ok(())
}

fn should_ignore_entry(prefix: &str, name: &str) -> bool {
    if matches!(name, ".git" | ".DS_Store" | "Thumbs.db" | FOLDER_MARK)
        || name.ends_with(".tmp")
        || name.ends_with('~')
    {
        return true;
    }
    // 严格隔离 .plinth/cache 与 .plinth/locks，不同步本机临时状态或写锁。
    prefix == ".plinth" && matches!(name, "cache" | "locks")
}

fn content_hash(key: Option<&[u8; 32]>, bytes: &[u8]) -> String {
    match key {
        Some(k) => hex_encode(&hmac_sha256(k, bytes)),
        None => sha256_hex(bytes),
    }
}

fn build_local_entry(key: Option<&[u8; 32]>, bytes: &[u8], modified_unix: u64) -> ManifestEntry {
    ManifestEntry {
        blob_hash: content_hash(key, bytes),
        size: bytes.len() as u64,
        modified_unix,
    }
}

/// 校验远端同步清单中的相对路径，阻止绝对路径、反斜杠、驱动器前缀、`..` 越界以及 `.git`/`.plinth/cache`/`.plinth/locks`。
fn is_safe_sync_rel(rel: &str) -> bool {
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
        if first.eq_ignore_ascii_case(".plinth")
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

fn object_key(blob_hash: &str, encrypted: bool) -> Result<String, String> {
    if !is_valid_blob_hash(blob_hash) {
        return Err("Invalid remote blob hash.".to_owned());
    }
    Ok(if encrypted {
        format!("objects/{blob_hash}.enc")
    } else {
        format!("objects/{blob_hash}.bin")
    })
}

/// Uploads a scanned file. `false` means that it is too large for the server.
fn upload_local(
    remote: &dyn RemoteStore,
    key: Option<&[u8; 32]>,
    rel: &str,
    local: &LocalScanned,
    uploaded: &mut HashSet<String>,
) -> Result<bool, String> {
    upload_blob_if_needed(remote, key, &local.entry, uploaded, || {
        read_scanned(key, rel, local)
    })
}

/// 上传远端还没有的内容；只有需要上传时才调用 `read` 取得内容。`false` 表示服务器因大小拒绝。
fn upload_blob_if_needed(
    remote: &dyn RemoteStore,
    key: Option<&[u8; 32]>,
    entry: &ManifestEntry,
    uploaded: &mut HashSet<String>,
    read: impl FnOnce() -> Result<Vec<u8>, String>,
) -> Result<bool, String> {
    // Refused contents of this run of the app, so that they are not sent again every minute.
    static REFUSED: Mutex<BTreeSet<(String, String)>> = Mutex::new(BTreeSet::new());
    let refused = || REFUSED.lock().unwrap_or_else(|e| e.into_inner());

    if uploaded.contains(&entry.blob_hash) {
        return Ok(true);
    }
    let id = (remote.identity(), entry.blob_hash.clone());
    if entry.size > remote.upload_limit() || refused().contains(&id) {
        return Ok(false);
    }
    let obj_key = object_key(&entry.blob_hash, key.is_some())?;
    if entry.size >= remote.direct_upload_limit() && remote.has_object(&obj_key)? {
        uploaded.insert(entry.blob_hash.clone());
        return Ok(true);
    }
    let bytes = read()?;
    let payload = match key {
        Some(k) => encrypt_blob(k, &bytes)?,
        None => bytes,
    };
    match remote.put_object(&obj_key, &payload, None) {
        Ok(_) => {
            uploaded.insert(entry.blob_hash.clone());
            Ok(true)
        }
        Err(error) if error.starts_with(TOO_LARGE) => {
            refused().insert(id);
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

fn fetch_remote_blob(
    remote: &dyn RemoteStore,
    key: Option<&[u8; 32]>,
    blob_hash: &str,
) -> Result<Vec<u8>, String> {
    let obj_key = object_key(blob_hash, key.is_some())?;
    let (bytes, _) = remote
        .get_object(&obj_key)?
        .ok_or_else(|| format!("Missing remote object {obj_key}"))?;
    match key {
        Some(k) => decrypt_blob(k, &bytes),
        None => Ok(bytes),
    }
}

fn write_local_synced_file(root: &Path, rel: &str, bytes: &[u8]) -> Result<(), String> {
    if !is_safe_sync_rel(rel) {
        return Err(format!("Refusing unsafe sync path: {rel:?}"));
    }
    let target = join_rel(root, rel);
    write_atomic_bytes(&target, bytes)
        .map_err(|e| format!("Failed writing {}: {e}", target.display()))
}

/// Writes `bytes` next to `rel` under a name of its own and returns that name.
fn write_sync_conflict_copy(root: &Path, rel: &str, bytes: &[u8]) -> Result<String, String> {
    if !is_safe_sync_rel(rel) {
        return Err(format!("Refusing unsafe sync conflict path: {rel:?}"));
    }
    #[cfg(not(target_arch = "wasm32"))]
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    #[cfg(target_arch = "wasm32")]
    let secs = {
        use std::sync::atomic::{AtomicU64, Ordering};
        static CONFLICT_SEQ: AtomicU64 = AtomicU64::new(1);
        CONFLICT_SEQ.fetch_add(1, Ordering::Relaxed)
    };
    let (dir, file) = match rel.rsplit_once('/') {
        Some((d, f)) => (Some(d), f),
        None => (None, rel),
    };
    let (stem, ext) = match file.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, Some(e)),
        _ => (file, None),
    };
    let mut candidate = String::new();
    for suffix in 0..1000 {
        let name = match (ext, suffix) {
            (Some(ext), 0) => format!("{stem}.sync-conflict-{secs}.{ext}"),
            (Some(ext), n) => format!("{stem}.sync-conflict-{secs}-{n}.{ext}"),
            (None, 0) => format!("{stem}.sync-conflict-{secs}"),
            (None, n) => format!("{stem}.sync-conflict-{secs}-{n}"),
        };
        candidate = match dir {
            Some(d) => format!("{d}/{name}"),
            None => name,
        };
        if !plinth_backend::fs::exists(root.join(&candidate)) {
            break;
        }
    }
    write_local_synced_file(root, &candidate, bytes)?;
    Ok(candidate)
}

fn load_baseline(path: &Path) -> WorkspaceManifest {
    let Ok(bytes) = plinth_backend::fs::read(path) else {
        return WorkspaceManifest::default();
    };
    WorkspaceManifest::from_json_bytes(&bytes).unwrap_or_default()
}
