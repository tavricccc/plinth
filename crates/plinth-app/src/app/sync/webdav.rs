//! 标准 WebDAV（坚果云、NAS 等）远端存储后端，支持 Basic / Bearer 鉴权与 `If-Match` 条件写。

use plinth_config::sync::{FolderSyncProfile, RemoteStore, SyncCredentials};

use super::curl::http_request;
use super::github::encode_base64;

pub(crate) struct WebDavStore {
    base_url: String,
    auth_header: String,
}

impl WebDavStore {
    pub(crate) fn from_profile(
        profile: &FolderSyncProfile,
        cred: &SyncCredentials,
    ) -> Result<Self, String> {
        let base = profile.remote_url.trim().trim_end_matches('/');
        if base.is_empty() {
            return Err("Missing WebDAV URL in sync profile.".to_owned());
        }
        let prefix = profile.prefix_or_branch.trim_matches('/');
        let base_url = if prefix.is_empty() {
            base.to_owned()
        } else {
            format!("{base}/{prefix}")
        };

        let auth_header = if let Some(user) = cred.username.as_deref().filter(|s| !s.is_empty()) {
            let pass = cred.password.as_deref().unwrap_or("");
            let raw = format!("{user}:{pass}");
            format!("Basic {}", encode_base64(raw.as_bytes()))
        } else if let Some(token) = cred.token.as_deref().filter(|s| !s.is_empty()) {
            format!("Bearer {token}")
        } else {
            return Err(
                "Missing WebDAV username/password or token in credentials store.".to_owned(),
            );
        };

        Ok(Self {
            base_url,
            auth_header,
        })
    }

    fn url_for(&self, key: &str) -> String {
        format!("{}/{}", self.base_url, key.trim_start_matches('/'))
    }

    fn headers(&self, extra: &[(&str, &str)]) -> Vec<(String, String)> {
        let mut list = vec![("Authorization".to_owned(), self.auth_header.clone())];
        for (k, v) in extra {
            list.push(((*k).to_owned(), (*v).to_owned()));
        }
        list
    }
}

impl RemoteStore for WebDavStore {
    fn identity(&self) -> String {
        self.base_url.clone()
    }

    fn get_object(&self, key: &str) -> Result<Option<(Vec<u8>, Option<String>)>, String> {
        let url = self.url_for(key);
        let resp = http_request("GET", &url, &self.headers(&[]), None)?;
        match resp.status {
            200..=299 => Ok(Some((resp.body, resp.etag))),
            404 => Ok(None),
            code => Err(format!("WebDAV GET {key} returned HTTP {code}")),
        }
    }

    fn put_object(
        &self,
        key: &str,
        data: &[u8],
        if_match: Option<&str>,
    ) -> Result<Option<String>, String> {
        if let Some((parent, _)) = key.rsplit_once('/') {
            let mkcol_url = self.url_for(parent);
            let _ = http_request("MKCOL", &mkcol_url, &self.headers(&[]), None);
        }
        let mut headers = self.headers(&[("Content-Type", "application/octet-stream")]);
        if let Some(etag) = if_match {
            headers.push(("If-Match".to_owned(), format!("\"{etag}\"")));
        }
        let resp = http_request("PUT", &self.url_for(key), &headers, Some(data))?;
        match resp.status {
            200..=299 => Ok(resp.etag),
            412 => Err(format!("WebDAV conditional write conflict (412) on {key}")),
            code => Err(format!("WebDAV PUT {key} returned HTTP {code}")),
        }
    }

    fn delete_object(&self, key: &str) -> Result<(), String> {
        let resp = http_request("DELETE", &self.url_for(key), &self.headers(&[]), None)?;
        match resp.status {
            200..=299 | 404 => Ok(()),
            code => Err(format!("WebDAV DELETE {key} returned HTTP {code}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use plinth_config::SyncConflictPolicy;
    use plinth_config::sync::{SyncChannelKind, SyncOptions, sync_workspace};

    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("plinth-worker-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 由 `cloud/plinth-sync-worker/test/engine.mjs` 启动本地 Worker 后运行。
    #[test]
    #[ignore = "needs a running sync worker"]
    fn syncs_through_the_worker() {
        let store = WebDavStore::from_profile(
            &FolderSyncProfile {
                remote_url: format!(
                    "{}v1/vaults/default",
                    std::env::var("PLINTH_SYNC_TEST_URL").unwrap()
                ),
                folder: PathBuf::new(),
                channel: SyncChannelKind::WebDav,
                enabled: true,
                bucket_or_repo: String::new(),
                prefix_or_branch: String::new(),
                region: String::new(),
                e2ee_enabled: false,
                last_synced_unix: None,
            },
            &SyncCredentials {
                token: std::env::var("PLINTH_SYNC_TEST_TOKEN").ok(),
                ..SyncCredentials::default()
            },
        )
        .unwrap();
        let (a, a_state) = (temp("a"), temp("a-state"));
        let (b, b_state) = (temp("b"), temp("b-state"));
        let sync = |root: &PathBuf, state: &PathBuf| {
            let options = SyncOptions {
                key: None,
                conflict_policy: SyncConflictPolicy::AutoMerge,
                discard: &|path| std::fs::remove_file(path),
            };
            sync_workspace(root, state, &store, &options).unwrap()
        };
        let read = |root: &PathBuf, name: &str| std::fs::read(root.join(name)).ok();

        std::fs::create_dir_all(a.join("日記")).unwrap();
        std::fs::write(a.join("日記/貓.md"), "一\n\n二\n").unwrap();
        std::fs::write(a.join("cat.png"), [0x89, 0, 255, 1]).unwrap();
        std::fs::write(a.join("old.md"), "old").unwrap();
        assert_eq!(sync(&a, &a_state).uploaded, 3);
        assert_eq!(sync(&b, &b_state).downloaded, 3);
        assert_eq!(read(&b, "cat.png"), Some(vec![0x89, 0, 255, 1]));

        std::fs::write(a.join("日記/貓.md"), "一 A\n\n二\n").unwrap();
        std::fs::remove_file(a.join("old.md")).unwrap();
        std::fs::write(b.join("日記/貓.md"), "一\n\n二 B\n").unwrap();
        sync(&a, &a_state);
        let summary = sync(&b, &b_state);
        assert_eq!((summary.merged, summary.deleted_local), (1, 1));
        sync(&a, &a_state);
        for root in [&a, &b] {
            assert_eq!(read(root, "日記/貓.md"), Some("一 A\n\n二 B\n".into()));
            assert_eq!(read(root, "old.md"), None);
        }
    }
}
