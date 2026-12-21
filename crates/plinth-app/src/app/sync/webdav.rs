//! Object transport for the personal cloud vault.

use plinth_config::sync::{FolderSyncProfile, RemoteStore, SyncCredentials, TOO_LARGE};

use super::curl::http_request;

pub(crate) struct WebDavStore {
    base_url: String,
    auth_header: String,
}

impl WebDavStore {
    pub(crate) fn from_profile(
        profile: &FolderSyncProfile,
        cred: &SyncCredentials,
    ) -> Result<Self, String> {
        let token = cred
            .token
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Missing cloud token.".to_owned())?;
        Ok(Self {
            base_url: profile.remote_url.trim().trim_end_matches('/').to_owned(),
            auth_header: format!("Bearer {token}"),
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

    fn direct_upload_limit(&self) -> u64 {
        plinth_config::sync::cloud::DIRECT_UPLOAD_LIMIT
    }

    fn upload_limit(&self) -> u64 {
        plinth_config::sync::cloud::UPLOAD_LIMIT
    }

    fn get_object(&self, key: &str) -> Result<Option<(Vec<u8>, Option<String>)>, String> {
        let url = self.url_for(key);
        plinth_config::sync::cloud::get(&self.base_url, key, |tag| {
            let mut headers = self.headers(&[]);
            if let Some(tag) = tag {
                headers.push(("If-None-Match".into(), format!("\"{tag}\"")));
            }
            let resp = http_request("GET", &url, &headers, None)?;
            Ok((resp.status, resp.body, resp.etag))
        })
    }

    fn has_object(&self, key: &str) -> Result<bool, String> {
        let resp = http_request("HEAD", &self.url_for(key), &self.headers(&[]), None)?;
        match resp.status {
            200..=299 => Ok(true),
            404 => Ok(false),
            code => Err(format!("Cloud HEAD {key} returned HTTP {code}")),
        }
    }

    fn put_object(
        &self,
        key: &str,
        data: &[u8],
        if_match: Option<&str>,
    ) -> Result<Option<String>, String> {
        let mut headers = self.headers(&[("Content-Type", "application/octet-stream")]);
        if let Some(etag) = if_match {
            headers.push(("If-Match".to_owned(), format!("\"{etag}\"")));
        }
        let resp = http_request("PUT", &self.url_for(key), &headers, Some(data))?;
        match resp.status {
            200..=299 => Ok(resp.etag),
            412 => Err(format!("WebDAV conditional write conflict (412) on {key}")),
            413 => Err(format!("{TOO_LARGE}: HTTP 413 on {key}")),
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
        assert_eq!(sync(&b, &b_state).downloaded, 0);
        std::fs::write(a.join("large.bin"), vec![7; 65536]).unwrap();
        assert_eq!(sync(&a, &a_state).uploaded, 1);
        assert_eq!(sync(&b, &b_state).downloaded, 1);
        assert_eq!(read(&b, "large.bin"), Some(vec![7; 65536]));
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
