use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::config::SyncConflictPolicy;

use super::credentials::{CredentialStore, SyncCredentials};
use super::e2ee::{
    chacha20_poly1305_open, chacha20_poly1305_seal, decrypt_blob, derive_master_key, encrypt_blob,
    hex_encode, hmac_sha256, pbkdf2_hmac_sha256_vec, sha256_hex, sigv4_headers,
};
use super::engine::{
    LOCAL_CHANGED, LocalDirStore, MemoryStore, RemoteStore, SyncOptions, TOO_LARGE, sync_workspace,
};
use super::profiles::{FolderSyncProfile, SyncChannelKind, SyncProfiles};

static TEST_SEQ: AtomicU64 = AtomicU64::new(1);

fn temp_dir(name: &str) -> PathBuf {
    let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "plinth-sync-test-{name}-{}-{seq}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn options(key: Option<&[u8; 32]>) -> SyncOptions<'_> {
    SyncOptions {
        key,
        conflict_policy: SyncConflictPolicy::AutoMerge,
        discard: &|path| std::fs::remove_file(path),
    }
}

#[test]
fn sha256_hmac_pbkdf2_and_chacha20_poly1305_match_official_test_vectors() {
    // NIST SHA-256("abc")
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );

    // RFC 4231 Test Case 2
    assert_eq!(
        hex_encode(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
        "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
    );

    // RFC 6070-style / PBKDF2-HMAC-SHA256 vector ("password", "salt", c=2, dkLen=32)
    assert_eq!(
        hex_encode(&pbkdf2_hmac_sha256_vec(b"password", b"salt", 2, 32)),
        "ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43"
    );

    // RFC 8439 Section 2.8.2 AEAD test vector
    let key: [u8; 32] = [
        0x80, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x8b, 0x8c, 0x8d, 0x8e,
        0x8f, 0x90, 0x91, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0x9b, 0x9c, 0x9d,
        0x9e, 0x9f,
    ];
    let nonce: [u8; 12] = [
        0x07, 0x00, 0x00, 0x00, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47,
    ];
    let aad: [u8; 12] = [
        0x50, 0x51, 0x52, 0x53, 0xc0, 0xc1, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7,
    ];
    let pt = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";
    let (ct, tag) = chacha20_poly1305_seal(&key, &nonce, &aad, pt);
    assert_eq!(hex_encode(&tag), "1ae10b594f09e26a7e902ecbd0600691");
    assert_eq!(
        chacha20_poly1305_open(&key, &nonce, &aad, &ct, &tag).unwrap(),
        pt
    );

    // 篡改任意密文或标签均应拒绝解密。
    let mut tampered = encrypt_blob(&key, b"Secret Markdown").unwrap();
    let last = tampered.len() - 1;
    tampered[last] ^= 0xff;
    assert!(decrypt_blob(&key, &tampered).is_err());

    // SigV4 签名头结构检查。
    let headers = sigv4_headers(
        "PUT",
        "/bucket/objects/abc.enc",
        "",
        "s3.example.com",
        "auto",
        "s3",
        "AKIAEXAMPLE",
        "SECRETKEY",
        b"cipher",
        "20261206T100000Z",
    );
    assert!(
        headers
            .iter()
            .any(|(k, v)| k == "Authorization" && v.contains("Signature="))
    );
}

#[test]
fn two_device_e2ee_sync_keeps_remote_opaque_merges_cleanly_and_protects_conflicts() {
    let dir = temp_dir("two-device");
    let dev_a = dir.join("device-a");
    let dev_b = dir.join("device-b");
    let state_a = dir.join("state-a");
    let state_b = dir.join("state-b");
    let remote_dir = dir.join("remote");

    std::fs::create_dir_all(dev_a.join(".plinth/cache")).unwrap();
    std::fs::create_dir_all(&dev_b).unwrap();
    std::fs::write(dev_a.join("TopSecretNote.md"), "Line 1\nLine 2\nLine 3\n").unwrap();
    std::fs::write(dev_a.join(".plinth/cache/index.bin"), b"CACHE_NOISE").unwrap();
    std::fs::write(dev_a.join(".DS_Store"), b"finder-junk").unwrap();

    let key = derive_master_key("correct horse battery staple", b"plinth-vault");
    let store = LocalDirStore::new(remote_dir.clone());

    // 设备 A 首次上传。
    let s1 = sync_workspace(&dev_a, &state_a, &store, &options(Some(&key))).unwrap();
    assert_eq!(s1.uploaded, 1);

    // 验证远端目录看不到任何明文内容和明文文件名，且未上传 .plinth/cache 与 .DS_Store。
    let mut remote_bytes_dump = Vec::new();
    fn visit(d: &std::path::Path, acc: &mut Vec<u8>) {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            acc.extend_from_slice(p.to_string_lossy().as_bytes());
            if p.is_dir() {
                visit(&p, acc);
            } else {
                acc.extend_from_slice(&std::fs::read(&p).unwrap());
            }
        }
    }
    visit(&remote_dir, &mut remote_bytes_dump);
    let dump_str = String::from_utf8_lossy(&remote_bytes_dump);
    assert!(!dump_str.contains("TopSecretNote"));
    assert!(!dump_str.contains("Line 1"));
    assert!(!dump_str.contains("CACHE_NOISE"));
    assert!(!dump_str.contains("finder-junk"));

    // 设备 B 同步拉取解密。
    let s2 = sync_workspace(&dev_b, &state_b, &store, &options(Some(&key))).unwrap();
    assert_eq!(s2.downloaded, 1);
    assert_eq!(
        std::fs::read_to_string(dev_b.join("TopSecretNote.md")).unwrap(),
        "Line 1\nLine 2\nLine 3\n"
    );

    // 双端同时修改不同段落 -> 先同步 A，再同步 B 自动三方合并。
    std::fs::write(
        dev_a.join("TopSecretNote.md"),
        "Line 1 (from A)\nLine 2\nLine 3\n",
    )
    .unwrap();
    std::fs::write(
        dev_b.join("TopSecretNote.md"),
        "Line 1\nLine 2\nLine 3 (from B)\n",
    )
    .unwrap();
    sync_workspace(&dev_a, &state_a, &store, &options(Some(&key))).unwrap();
    let s_merge = sync_workspace(&dev_b, &state_b, &store, &options(Some(&key))).unwrap();
    assert_eq!(s_merge.merged, 1);
    assert_eq!(s_merge.conflicts, 0);
    assert_eq!(
        std::fs::read_to_string(dev_b.join("TopSecretNote.md")).unwrap(),
        "Line 1 (from A)\nLine 2\nLine 3 (from B)\n"
    );

    // 同步回 A，两边内容完全一致。
    let s_back = sync_workspace(&dev_a, &state_a, &store, &options(Some(&key))).unwrap();
    assert_eq!(s_back.downloaded, 1);
    assert_eq!(
        std::fs::read_to_string(dev_a.join("TopSecretNote.md")).unwrap(),
        "Line 1 (from A)\nLine 2\nLine 3 (from B)\n"
    );

    // 交叉冲突同一行 -> 生成 .sync-conflict-* 副本，绝不丢失任何一边。
    std::fs::write(
        dev_a.join("TopSecretNote.md"),
        "A conflict\nLine 2\nLine 3 (from B)\n",
    )
    .unwrap();
    std::fs::write(
        dev_b.join("TopSecretNote.md"),
        "B conflict\nLine 2\nLine 3 (from B)\n",
    )
    .unwrap();
    sync_workspace(&dev_a, &state_a, &store, &options(Some(&key))).unwrap();
    let s_conflict = sync_workspace(&dev_b, &state_b, &store, &options(Some(&key))).unwrap();
    assert_eq!(s_conflict.conflicts, 1);
    let has_conflict_copy = std::fs::read_dir(&dev_b)
        .unwrap()
        .filter_map(|e| e.ok())
        .any(|e| e.file_name().to_string_lossy().contains(".sync-conflict-"));
    assert!(has_conflict_copy);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn encrypt_blob_uses_unique_random_nonces() {
    use std::collections::HashSet;

    let key = derive_master_key("correct horse battery staple", b"plinth:vault");
    let mut nonces = HashSet::new();
    for _ in 0..32 {
        let envelope = encrypt_blob(&key, b"same").unwrap();
        let nonce: [u8; 12] = envelope[8..20].try_into().unwrap();
        assert_ne!(nonce, [0u8; 12]);
        assert!(nonces.insert(nonce), "duplicate E2EE nonce generated");
        assert_eq!(decrypt_blob(&key, &envelope).unwrap(), b"same");
    }
}

#[test]
fn sync_manifest_rejects_traversal_paths_and_invalid_blob_hashes() {
    use super::WorkspaceManifest;

    let valid_hash = "0".repeat(64);
    for bad_rel in [
        "../outside.md",
        "notes/../../outside.md",
        "/etc/passwd",
        r"notes\escape.md",
        "C:evil.md",
        ".git/hooks/post-checkout",
        ".plinth/cache/a.json",
        ".plinth/locks/x.lock",
    ] {
        let json = format!(
            r#"{{"version":1,"files":{{{:?}:{{"blobHash":"{valid_hash}","size":1,"modifiedUnix":1}}}}}}"#,
            bad_rel
        );
        assert!(
            WorkspaceManifest::from_json_bytes(json.as_bytes()).is_err(),
            "should reject rel={bad_rel:?}"
        );
    }

    let bad_hash =
        r#"{"version":1,"files":{"ok.md":{"blobHash":"../../evil","size":1,"modifiedUnix":1}}}"#;
    assert!(WorkspaceManifest::from_json_bytes(bad_hash.as_bytes()).is_err());

    let ok_json = format!(
        r#"{{"version":1,"files":{{"notes/a.md":{{"blobHash":"{valid_hash}","size":1,"modifiedUnix":1}}}}}}"#
    );
    assert!(WorkspaceManifest::from_json_bytes(ok_json.as_bytes()).is_ok());
}

#[test]
fn credentials_redacted_debug_permissions_and_profiles_round_trip() {
    let dir = temp_dir("creds");
    let cred_path = dir.join("credentials.json");
    let prof_path = dir.join("sync-profiles.json");
    let folder = dir.join("vault");
    std::fs::create_dir_all(&folder).unwrap();

    let mut store = CredentialStore::default();
    let cred = SyncCredentials {
        token: Some("ghp_super_secret".to_owned()),
        username: Some("alice".to_owned()),
        password: Some("pw123".to_owned()),
        access_key: Some("AKIA123".to_owned()),
        secret_key: Some("SECRET456".to_owned()),
        e2ee_passphrase: Some("master-pass".to_owned()),
    };
    let dbg = format!("{cred:?}");
    assert!(!dbg.contains("ghp_super_secret"));
    assert!(!dbg.contains("SECRET456"));
    assert!(!dbg.contains("master-pass"));
    assert!(dbg.contains("[REDACTED]"));

    store.set(&folder, cred.clone());
    store.save_to(&cred_path).unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&cred_path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    let loaded_creds = CredentialStore::load_from(&cred_path);
    assert_eq!(loaded_creds.get(&folder), Some(&cred));

    let mut profiles = SyncProfiles::default();
    profiles.upsert(FolderSyncProfile {
        folder: folder.clone(),
        channel: SyncChannelKind::S3,
        enabled: true,
        remote_url: "https://r2.example.com".to_owned(),
        bucket_or_repo: "notes".to_owned(),
        prefix_or_branch: "vault/".to_owned(),
        region: "auto".to_owned(),
        e2ee_enabled: true,
        last_synced_unix: Some(1_700_000_000),
    });
    profiles.save_to(&prof_path).unwrap();
    let parsed = SyncProfiles::parse(&std::fs::read_to_string(&prof_path).unwrap());
    assert_eq!(
        parsed.for_folder(&folder).unwrap().channel,
        SyncChannelKind::S3
    );

    let _ = std::fs::remove_dir_all(&dir);
}

type GetHook<'a> = Box<dyn Fn(&str) + 'a>;

/// 带标识的内存远端；`on_get` 在每次读取对象时执行，用来模拟传输期间的本地保存。
struct NamedStore<'a> {
    name: &'static str,
    inner: MemoryStore,
    on_get: Option<GetHook<'a>>,
}

impl NamedStore<'_> {
    fn new(name: &'static str) -> Self {
        Self {
            name,
            inner: MemoryStore::default(),
            on_get: None,
        }
    }
}

impl RemoteStore for NamedStore<'_> {
    fn identity(&self) -> String {
        self.name.to_owned()
    }

    fn get_object(&self, key: &str) -> Result<Option<(Vec<u8>, Option<String>)>, String> {
        if let Some(hook) = &self.on_get {
            hook(key);
        }
        self.inner.get_object(key)
    }

    fn put_object(
        &self,
        key: &str,
        data: &[u8],
        if_match: Option<&str>,
    ) -> Result<Option<String>, String> {
        self.inner.put_object(key, data, if_match)
    }

    fn delete_object(&self, key: &str) -> Result<(), String> {
        self.inner.delete_object(key)
    }
}

fn sync(
    root: &std::path::Path,
    state: &std::path::Path,
    store: &NamedStore<'_>,
) -> Result<(), String> {
    sync_workspace(root, state, store, &options(None)).map(|_| ())
}

#[test]
fn a_new_or_emptied_remote_never_deletes_local_notes() {
    let (root, state) = (temp_dir("target-root"), temp_dir("target-state"));
    std::fs::write(root.join("a.md"), "alpha").unwrap();
    sync(&root, &state, &NamedStore::new("first")).unwrap();

    // 换到另一个已有内容的远端：旧基线不能让 a.md 被当成「远端删掉了」。
    let other = NamedStore::new("second");
    let (seed, seed_state) = (temp_dir("seed-root"), temp_dir("seed-state"));
    std::fs::write(seed.join("b.md"), "beta").unwrap();
    sync(&seed, &seed_state, &other).unwrap();
    sync(&root, &state, &other).unwrap();
    assert_eq!(std::fs::read_to_string(root.join("a.md")).unwrap(), "alpha");
    assert_eq!(std::fs::read_to_string(root.join("b.md")).unwrap(), "beta");

    // 同一个远端被清空重建：本地文件重新上传，不删除。
    let rebuilt = NamedStore::new("second");
    rebuilt
        .put_object("manifest.json", br#"{"version":1,"files":{}}"#, None)
        .unwrap();
    sync(&root, &state, &rebuilt).unwrap();
    assert_eq!(std::fs::read_to_string(root.join("a.md")).unwrap(), "alpha");
    assert_eq!(std::fs::read_to_string(root.join("b.md")).unwrap(), "beta");
}

#[test]
fn edits_saved_during_transfer_are_not_overwritten() {
    let (a, a_state) = (temp_dir("race-a"), temp_dir("race-a-state"));
    let (b, b_state) = (temp_dir("race-b"), temp_dir("race-b-state"));
    let mut store = NamedStore::new("race");
    std::fs::write(a.join("n.md"), "one\n\ntwo\n").unwrap();
    sync(&a, &a_state, &store).unwrap();
    sync(&b, &b_state, &store).unwrap();
    std::fs::write(a.join("n.md"), "one A\n\ntwo\n").unwrap();
    sync(&a, &a_state, &store).unwrap();

    let target = b.join("n.md");
    store.on_get = Some(Box::new(move |key: &str| {
        if key.starts_with("objects/") {
            std::fs::write(&target, "one\n\ntwo B\n").unwrap();
        }
    }));
    let error = sync(&b, &b_state, &store).unwrap_err();
    assert!(error.starts_with(LOCAL_CHANGED), "{error}");
    assert_eq!(
        std::fs::read_to_string(b.join("n.md")).unwrap(),
        "one\n\ntwo B\n"
    );

    // 下一轮把两边的改动合并。
    store.on_get = None;
    sync(&b, &b_state, &store).unwrap();
    assert_eq!(
        std::fs::read_to_string(b.join("n.md")).unwrap(),
        "one A\n\ntwo B\n"
    );
}

#[test]
fn files_deleted_elsewhere_are_handed_to_the_trash() {
    let (a, a_state) = (temp_dir("trash-a"), temp_dir("trash-a-state"));
    let (b, b_state) = (temp_dir("trash-b"), temp_dir("trash-b-state"));
    let store = NamedStore::new("trash");
    std::fs::write(a.join("gone.md"), "old").unwrap();
    std::fs::write(a.join("kept.md"), "kept").unwrap();
    sync(&a, &a_state, &store).unwrap();
    sync(&b, &b_state, &store).unwrap();
    std::fs::remove_file(a.join("gone.md")).unwrap();
    sync(&a, &a_state, &store).unwrap();

    let refuse = SyncOptions {
        discard: &|_| Err(std::io::Error::other("no trash")),
        ..options(None)
    };
    assert!(sync_workspace(&b, &b_state, &store, &refuse).is_err());
    assert!(
        b.join("gone.md").exists(),
        "nothing is lost without a trash"
    );

    let trash = temp_dir("trash-can");
    let keep = SyncOptions {
        discard: &|path| std::fs::rename(path, trash.join(path.file_name().unwrap())),
        ..options(None)
    };
    let summary = sync_workspace(&b, &b_state, &store, &keep).unwrap();
    assert_eq!(summary.deleted_local, 1);
    assert!(!b.join("gone.md").exists());
    assert_eq!(
        std::fs::read_to_string(trash.join("gone.md")).unwrap(),
        "old"
    );
}

#[test]
fn a_new_modification_time_alone_does_not_rewrite_the_manifest() {
    let (a, a_state) = (temp_dir("mtime-a"), temp_dir("mtime-a-state"));
    let store = NamedStore::new("mtime");
    std::fs::write(a.join("a.md"), "same").unwrap();
    sync(&a, &a_state, &store).unwrap();
    let before = store.get_object("manifest.json").unwrap();
    std::fs::File::options()
        .write(true)
        .open(a.join("a.md"))
        .unwrap()
        .set_modified(std::time::SystemTime::UNIX_EPOCH)
        .unwrap();
    sync(&a, &a_state, &store).unwrap();
    assert_eq!(store.get_object("manifest.json").unwrap(), before);
}

/// 只有区分大小写的文件系统才会出现仅大小写不同的两个文件。
#[cfg(target_os = "linux")]
#[test]
fn skipped_files_are_not_deleted_from_the_remote() {
    let (a, a_state) = (temp_dir("skip-a"), temp_dir("skip-a-state"));
    let store = NamedStore::new("skip");
    std::fs::write(a.join("b.md"), "lower").unwrap();
    sync(&a, &a_state, &store).unwrap();
    std::fs::write(a.join("B.md"), "upper").unwrap();
    sync(&a, &a_state, &store).unwrap();
    let (manifest, _) = store.get_object("manifest.json").unwrap().unwrap();
    assert!(String::from_utf8(manifest).unwrap().contains("\"b.md\""));
}

#[test]
fn starter_notes_stay_local_until_edited_and_yield_to_real_notes() {
    use plinth_markdown::daily::DateKey;
    let dir = temp_dir("starter");
    let remote = MemoryStore::default();
    let a = dir.join("a");
    let b = dir.join("b");
    let today = DateKey::new(2026, 12, 31).unwrap();
    for root in [&a, &b] {
        std::fs::create_dir_all(root).unwrap();
        let state = root.with_extension("state");
        assert!(super::starter::install(root, &state.join("sync-state"), today).unwrap());
        let summary = sync_workspace(root, &state, &remote, &options(None)).unwrap();
        assert_eq!(summary.uploaded, 0);
        assert!(
            std::fs::read_to_string(root.join("待辦.md"))
                .unwrap()
                .contains("@2027-01-01")
        );
        assert!(root.join("日記/隨手記/2026-12-31.md").is_file());
    }
    let pin = super::starter::PIN;
    std::fs::write(a.join(pin), "edited").unwrap();
    let sync = |root: &PathBuf| {
        sync_workspace(root, &root.with_extension("state"), &remote, &options(None)).unwrap()
    };
    assert_eq!(sync(&a).uploaded, 1);
    let received = sync(&b);
    assert_eq!((received.downloaded, received.conflicts), (1, 0));
    assert_eq!(std::fs::read_to_string(b.join(pin)).unwrap(), "edited");
    assert!(!super::starter::install(&a, &dir.join("other"), today).unwrap());
    std::fs::remove_dir_all(&a).unwrap();
    std::fs::create_dir(&a).unwrap();
    assert!(
        !super::starter::install(&a, &a.with_extension("state").join("sync-state"), today).unwrap()
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn synced_trash_restores_without_clobbering_and_propagates_last_purge() {
    use super::trash;
    let dir = temp_dir("shared-trash");
    let remote = MemoryStore::default();
    let a = dir.join("a");
    let b = dir.join("b");
    for vault in [&a, &b] {
        std::fs::create_dir(vault).unwrap();
    }
    let sync = |root: &PathBuf| {
        sync_workspace(root, &root.with_extension("state"), &remote, &options(None)).unwrap()
    };
    let name = "Note.md";
    std::fs::write(a.join(name), "original").unwrap();
    sync(&a);
    sync(&b);
    trash::add(&a, &a.join(name)).unwrap();
    sync(&a);
    sync(&b);
    assert!(!b.join(name).exists());
    let item = trash::items(&b).unwrap().pop().unwrap();
    std::fs::write(b.join(name), "new").unwrap();
    item.finish(&b, false).unwrap();
    sync(&b);
    sync(&a);
    assert_eq!(std::fs::read_to_string(a.join(name)).unwrap(), "new");
    assert_eq!(
        std::fs::read_to_string(a.join("Note 2.md")).unwrap(),
        "original"
    );
    assert!(trash::items(&a).unwrap().is_empty());
    for path in [name, "Note 2.md"] {
        trash::add(&a, &a.join(path)).unwrap();
    }
    sync(&a);
    sync(&b);
    for item in trash::items(&b).unwrap() {
        item.finish(&b, true).unwrap();
    }
    sync(&b);
    sync(&a);
    assert!(trash::items(&a).unwrap().is_empty());
    assert!(trash::items(&b).unwrap().is_empty());
    std::fs::create_dir(a.join("Folder")).unwrap();
    std::fs::write(a.join("Folder/n.md"), "text").unwrap();
    trash::add(&a, &a.join("Folder")).unwrap();
    sync(&a);
    sync(&b);
    trash::items(&b).unwrap()[0].finish(&b, false).unwrap();
    assert_eq!(
        std::fs::read_to_string(b.join("Folder/n.md")).unwrap(),
        "text"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// Two devices that share one server, for tests of whole rounds.
struct Pair {
    dir: PathBuf,
    a: PathBuf,
    b: PathBuf,
    remote: SmallStore,
}

/// A server that refuses objects over 1000 bytes and counts how often it did.
#[derive(Default)]
struct SmallStore {
    name: String,
    inner: MemoryStore,
    refused: std::cell::Cell<usize>,
}

impl RemoteStore for SmallStore {
    fn identity(&self) -> String {
        self.name.clone()
    }

    fn get_object(&self, key: &str) -> Result<Option<(Vec<u8>, Option<String>)>, String> {
        self.inner.get_object(key)
    }

    fn put_object(
        &self,
        key: &str,
        data: &[u8],
        if_match: Option<&str>,
    ) -> Result<Option<String>, String> {
        if key.starts_with("objects/") && data.len() > 1000 {
            self.refused.set(self.refused.get() + 1);
            return Err(format!("{TOO_LARGE}: HTTP 413"));
        }
        self.inner.put_object(key, data, if_match)
    }

    fn delete_object(&self, key: &str) -> Result<(), String> {
        self.inner.delete_object(key)
    }
}

impl Pair {
    fn new(name: &str) -> Self {
        let dir = temp_dir(name);
        let (a, b) = (dir.join("a"), dir.join("b"));
        for vault in [&a, &b] {
            std::fs::create_dir(vault).unwrap();
        }
        let remote = SmallStore {
            name: dir.display().to_string(),
            ..SmallStore::default()
        };
        Self { dir, a, b, remote }
    }

    fn sync(&self, root: &std::path::Path) -> super::SyncSummary {
        let state = root.with_extension("state");
        sync_workspace(root, &state, &self.remote, &options(None)).unwrap()
    }

    /// Syncs until both devices have seen everything, then checks that nothing keeps changing.
    fn settle(&self) {
        for root in [&self.a, &self.b, &self.a, &self.b] {
            self.sync(root);
        }
        let before = self.remote.get_object("manifest.json").unwrap();
        self.sync(&self.a);
        self.sync(&self.b);
        assert_eq!(self.remote.get_object("manifest.json").unwrap(), before);
    }
}

impl Drop for Pair {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_file_the_server_refuses_does_not_hold_up_the_others() {
    let pair = Pair::new("oversized");
    std::fs::write(pair.a.join("grows.bin"), "small").unwrap();
    pair.settle();

    std::fs::write(pair.a.join("grows.bin"), vec![1; 2000]).unwrap();
    std::fs::write(pair.a.join("huge.bin"), vec![2; 2000]).unwrap();
    std::fs::write(pair.a.join("note.md"), "text").unwrap();
    let summary = pair.sync(&pair.a);
    assert_eq!(summary.oversized, ["grows.bin", "huge.bin"]);
    assert_eq!(summary.uploaded, 1);
    assert_eq!(pair.sync(&pair.a).oversized.len(), 2, "still reported");
    assert_eq!(pair.remote.refused.get(), 2, "but not sent again");

    pair.sync(&pair.b);
    assert_eq!(std::fs::read(pair.b.join("grows.bin")).unwrap(), b"small");
    assert!(pair.b.join("note.md").exists() && !pair.b.join("huge.bin").exists());
    pair.settle();
    assert_eq!(std::fs::read(pair.a.join("huge.bin")).unwrap().len(), 2000);

    // Once it fits, it is an ordinary change.
    std::fs::write(pair.a.join("grows.bin"), "fits").unwrap();
    assert_eq!(pair.sync(&pair.a).oversized, ["huge.bin"]);
    pair.sync(&pair.b);
    assert_eq!(std::fs::read(pair.b.join("grows.bin")).unwrap(), b"fits");
}

#[test]
fn a_merge_that_became_too_large_loses_nothing() {
    let pair = Pair::new("oversized-merge");
    let text = |first: &str, last: &str| format!("{first}\n\nmiddle\n\n{last}\n");
    let read = |root: &PathBuf| std::fs::read_to_string(root.join("n.md")).unwrap();
    std::fs::write(pair.a.join("n.md"), text("1", "2")).unwrap();
    pair.settle();
    let (first, last) = ("a".repeat(700), "b".repeat(700));
    std::fs::write(pair.a.join("n.md"), text(&first, "2")).unwrap();
    std::fs::write(pair.b.join("n.md"), text("1", &last)).unwrap();
    pair.sync(&pair.a);
    assert_eq!(pair.sync(&pair.b).oversized, ["n.md"]);
    pair.settle();
    assert_eq!(read(&pair.a), text(&first, "2"));
    assert_eq!(read(&pair.b), text(&first, &last));
}

#[test]
fn empty_folders_are_created_renamed_and_deleted_everywhere() {
    let pair = Pair::new("folders");
    // An empty server counts as a lost one, which deletes nothing.
    std::fs::write(pair.a.join("keep.md"), "keep").unwrap();
    let (a, b) = (&pair.a, &pair.b);
    std::fs::create_dir_all(a.join("計畫/空的/更空")).unwrap();
    std::fs::create_dir(a.join("one")).unwrap();
    std::fs::write(a.join("one/n.md"), "n").unwrap();
    std::fs::write(a.join("one/data.xyz"), [0, 159, 146]).unwrap();
    pair.settle();
    assert!(b.join("計畫/空的/更空").is_dir());
    assert_eq!(
        std::fs::read_dir(b.join("計畫/空的/更空")).unwrap().count(),
        0
    );
    assert_eq!(
        std::fs::read(b.join("one/data.xyz")).unwrap(),
        [0, 159, 146]
    );

    // Renamed and moved while the other device was offline.
    std::fs::rename(b.join("計畫"), b.join("one/plan")).unwrap();
    pair.settle();
    assert!(a.join("one/plan/空的/更空").is_dir() && !a.join("計畫").exists());

    // The last note leaves, the folder stays.
    std::fs::remove_file(a.join("one/n.md")).unwrap();
    std::fs::remove_file(a.join("one/data.xyz")).unwrap();
    std::fs::remove_dir_all(a.join("one/plan")).unwrap();
    pair.settle();
    assert!(b.join("one").is_dir());
    assert_eq!(std::fs::read_dir(b.join("one")).unwrap().count(), 0);

    // A folder deleted with its notes does not come back as an empty one.
    std::fs::write(a.join("one/n.md"), "n").unwrap();
    pair.settle();
    std::fs::remove_dir_all(b.join("one")).unwrap();
    pair.settle();
    assert!(!a.join("one").exists() && !b.join("one").exists());
}

#[test]
fn own_templates_are_the_same_on_every_device() {
    let pair = Pair::new("templates");
    std::fs::write(pair.a.join("keep.md"), "keep").unwrap();
    for (rel, text) in [("templates/週會.md", "one"), (".templates/old.md", "old")] {
        std::fs::create_dir_all(pair.a.join(rel).parent().unwrap()).unwrap();
        std::fs::write(pair.a.join(rel), text).unwrap();
    }
    let both = |expected: &[(&str, &str)]| {
        pair.settle();
        for root in [&pair.a, &pair.b] {
            let found = crate::templates::custom(root);
            let found: Vec<_> = (found.iter())
                .map(|t| (t.name.as_str(), t.body.as_str()))
                .collect();
            assert_eq!(found, expected);
        }
    };
    both(&[("週會", "one"), ("old", "old")]);
    std::fs::write(pair.b.join("templates/週會.md"), "two").unwrap();
    std::fs::write(pair.b.join("templates/新的.md"), "new").unwrap();
    both(&[("新的", "new"), ("週會", "two"), ("old", "old")]);
    std::fs::remove_file(pair.b.join("templates/週會.md")).unwrap();
    std::fs::remove_file(pair.a.join(".templates/old.md")).unwrap();
    both(&[("新的", "new")]);
}

#[test]
fn a_folder_someone_still_writes_in_survives_its_deletion() {
    let pair = Pair::new("folder-race");
    // An empty server counts as a lost one, which deletes nothing.
    std::fs::write(pair.a.join("keep.md"), "keep").unwrap();
    std::fs::create_dir(pair.a.join("f")).unwrap();
    std::fs::write(pair.a.join("f/old.md"), "old").unwrap();
    pair.settle();
    std::fs::remove_dir_all(pair.a.join("f")).unwrap();
    std::fs::write(pair.b.join("f/new.md"), "new").unwrap();
    pair.settle();
    for root in [&pair.a, &pair.b] {
        assert_eq!(std::fs::read(root.join("f/new.md")).unwrap(), b"new");
        assert!(!root.join("f/old.md").exists());
    }
}

#[test]
fn a_deleted_folder_keeps_its_empty_folders_until_it_is_purged() {
    use super::trash;
    let pair = Pair::new("folder-trash");
    std::fs::create_dir_all(pair.a.join("f/empty")).unwrap();
    std::fs::write(pair.a.join("f/n.md"), "n").unwrap();
    pair.settle();
    trash::add(&pair.a, &pair.a.join("f")).unwrap();
    pair.settle();
    assert!(!pair.b.join("f").exists());
    trash::items(&pair.b).unwrap()[0]
        .finish(&pair.b, false)
        .unwrap();
    pair.settle();
    for root in [&pair.a, &pair.b] {
        assert!(root.join("f/empty").is_dir() && root.join("f/n.md").exists());
        assert!(trash::items(root).unwrap().is_empty());
    }
    trash::add(&pair.a, &pair.a.join("f")).unwrap();
    pair.settle();
    trash::items(&pair.b).unwrap()[0]
        .finish(&pair.b, true)
        .unwrap();
    pair.settle();
    for root in [&pair.a, &pair.b] {
        assert!(trash::items(root).unwrap().is_empty() && !root.join("f").exists());
    }
}

#[test]
fn both_versions_of_a_conflict_reach_every_device() {
    let pair = Pair::new("conflict-copy");
    std::fs::write(pair.a.join("n.md"), "old").unwrap();
    pair.settle();
    std::fs::write(pair.a.join("n.md"), "from a").unwrap();
    std::fs::write(pair.b.join("n.md"), "from b").unwrap();
    pair.sync(&pair.a);
    assert_eq!(pair.sync(&pair.b).conflicts, 1);
    pair.sync(&pair.a);
    for root in [&pair.a, &pair.b] {
        let mut texts: Vec<_> = std::fs::read_dir(root)
            .unwrap()
            .map(|entry| std::fs::read_to_string(entry.unwrap().path()).unwrap())
            .collect();
        texts.sort();
        assert_eq!(texts, ["from a", "from b"]);
    }
    pair.settle();
}

#[test]
fn a_lost_file_list_does_not_empty_recently_deleted() {
    use super::trash;
    let pair = Pair::new("wiped");
    std::fs::write(pair.a.join("n.md"), "n").unwrap();
    std::fs::write(pair.a.join("gone.md"), "gone").unwrap();
    trash::add(&pair.a, &pair.a.join("gone.md")).unwrap();
    pair.settle();
    let empty = br#"{"version":1,"files":{}}"#;
    pair.remote
        .put_object("manifest.json", empty, None)
        .unwrap();
    pair.settle();
    for root in [&pair.a, &pair.b] {
        assert!(root.join("n.md").exists());
        assert_eq!(trash::items(root).unwrap().len(), 1);
    }
}
