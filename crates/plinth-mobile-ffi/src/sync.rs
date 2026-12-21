//! Runs the desktop sync engine on the phone. Rust decides what to transfer and merge; the app
//! only performs the HTTP requests.

use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use plinth_config::SyncConflictPolicy;
use plinth_config::sync::e2ee::sha256_hex;
use plinth_config::sync::{
    LOCAL_CHANGED, RemoteStore, SyncOptions, SyncSummary, TOO_LARGE, sync_with_baseline,
};
use plinth_core::diff::{Merge3Result, merge3};
use serde::Serialize;

/// Rounds to try when a file or the remote changes while a sync is running.
const ATTEMPTS: usize = 4;

/// One request to the sync server, relative to the vault URL.
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    /// `GET`, `HEAD`, `PUT` or `DELETE`.
    pub method: &'a str,
    /// Object key, such as `manifest.json`.
    pub key: &'a str,
    /// Validator for If-None-Match on GET or If-Match on PUT.
    pub if_match: Option<&'a str>,
    /// Body of a `PUT`.
    pub body: &'a [u8],
}

/// Reply to a [`Request`]. A status of 0 means the server was not reached.
#[derive(Debug, Clone, Default)]
pub struct Reply {
    /// HTTP status.
    pub status: u16,
    /// `ETag` without quotes.
    pub etag: Option<String>,
    /// Response body, or the reason when the server was not reached.
    pub body: Vec<u8>,
}

/// Result of a sync as shown to the user.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    /// Whether local files were changed, so open views must reload.
    pub local_changed: bool,
    /// Conflict copies written in this round.
    pub conflicts: usize,
    /// Files that are too large for the server. The others were synced.
    pub oversized: Vec<String>,
    /// `offline`, `unauthorized`, `busy`, `server` or `local`; absent on success.
    pub error: Option<&'static str>,
    /// Detail for `error`.
    pub message: Option<String>,
}

const OFFLINE: &str = "offline: ";
const UNAUTHORIZED: &str = "unauthorized: ";
const SERVER: &str = "server: ";
const REMOTE_CHANGED: &str = "Remote changed during sync";

struct HttpStore<F> {
    identity: String,
    send: F,
}

impl<F: Fn(Request<'_>) -> Reply> HttpStore<F> {
    fn request(&self, request: Request<'_>) -> Result<Reply, String> {
        let reply = (self.send)(request);
        let detail = || String::from_utf8_lossy(&reply.body[..reply.body.len().min(300)]);
        match reply.status {
            200..=299 | 404 => Ok(reply),
            304 if request.method == "GET" => Ok(reply),
            0 => Err(format!("{OFFLINE}{}", detail())),
            401 | 403 => Err(format!("{UNAUTHORIZED}HTTP {}", reply.status)),
            413 => Err(format!("{TOO_LARGE}: {}", detail())),
            409 | 412 => Err(REMOTE_CHANGED.to_owned()),
            status => Err(format!("{SERVER}HTTP {status} {}", detail())),
        }
    }
}

impl<F: Fn(Request<'_>) -> Reply> RemoteStore for HttpStore<F> {
    fn identity(&self) -> String {
        self.identity.clone()
    }

    fn direct_upload_limit(&self) -> u64 {
        plinth_config::sync::cloud::DIRECT_UPLOAD_LIMIT
    }

    fn upload_limit(&self) -> u64 {
        plinth_config::sync::cloud::UPLOAD_LIMIT
    }

    fn get_object(&self, key: &str) -> Result<Option<(Vec<u8>, Option<String>)>, String> {
        plinth_config::sync::cloud::get(&self.identity, key, |tag| {
            let reply = self.request(Request {
                method: "GET",
                key,
                if_match: tag,
                body: &[],
            })?;
            Ok((reply.status, reply.body, reply.etag))
        })
    }

    fn has_object(&self, key: &str) -> Result<bool, String> {
        let reply = self.request(Request {
            method: "HEAD",
            key,
            if_match: None,
            body: &[],
        })?;
        Ok(reply.status != 404)
    }

    fn put_object(
        &self,
        key: &str,
        data: &[u8],
        if_match: Option<&str>,
    ) -> Result<Option<String>, String> {
        let reply = self.request(Request {
            method: "PUT",
            key,
            if_match,
            body: data,
        })?;
        if reply.status == 404 {
            return Err(format!("{SERVER}HTTP 404"));
        }
        Ok(reply.etag)
    }

    fn delete_object(&self, key: &str) -> Result<(), String> {
        self.request(Request {
            method: "DELETE",
            key,
            if_match: None,
            body: &[],
        })
        .map(|_| ())
    }
}

/// Moves a file that was deleted on another device to `trash`, in the layout of the app's own trash:
/// `<seconds>-<unique>/<path in the vault>`.
fn discard(root: &Path, trash: &Path, path: &Path) -> std::io::Result<()> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs());
    let number = COUNT.fetch_add(1, Ordering::Relaxed);
    let relative = path.strip_prefix(root).map_err(std::io::Error::other)?;
    let target = trash
        .join(format!("{seconds}-sync{}-{number}", std::process::id()))
        .join(relative);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(path, target)
}

/// Syncs `root` with the vault reached through `send`. `identity` is the vault URL. `support` holds
/// the state of the sync in `Sync` and deleted notes in `Trash`.
///
/// The baseline does not depend on the path of `root`: iOS moves the app container on updates.
pub fn sync(
    root: &Path,
    support: &Path,
    identity: &str,
    send: impl Fn(Request<'_>) -> Reply,
) -> Outcome {
    let store = HttpStore {
        identity: identity.to_owned(),
        send,
    };
    let state = format!("Sync/{}.json", sha256_hex(identity.as_bytes()));
    let baseline = support.join(state);
    let trash = support.join("Trash");
    let options = SyncOptions {
        key: None,
        conflict_policy: SyncConflictPolicy::AutoMerge,
        discard: &|path| discard(root, &trash, path),
    };
    // Counts every attempt: an aborted one may have written files and conflict copies already.
    let mut summary = SyncSummary::default();
    let mut result = Ok(());
    for _ in 0..ATTEMPTS {
        result = sync_with_baseline(root, &baseline, &store, &options, &mut summary);
        match &result {
            Err(e) if e.starts_with(LOCAL_CHANGED) || e == REMOTE_CHANGED => {}
            _ => break,
        }
    }
    let (error, message) = result.err().map(|error| classify(&error)).unzip();
    Outcome {
        local_changed: summary.downloaded
            + summary.merged
            + summary.deleted_local
            + summary.conflicts
            > 0,
        conflicts: summary.conflicts,
        oversized: summary.oversized,
        error,
        message,
    }
}

/// Kind and detail of a failure.
fn classify(error: &str) -> (&'static str, String) {
    let (kind, message) = [
        (OFFLINE, "offline"),
        (UNAUTHORIZED, "unauthorized"),
        (SERVER, "server"),
        (TOO_LARGE, "server"),
    ]
    .into_iter()
    .find_map(|(prefix, kind)| Some((kind, error.strip_prefix(prefix)?)))
    .unwrap_or_else(|| {
        let busy = error.starts_with(LOCAL_CHANGED) || error == REMOTE_CHANGED;
        (if busy { "busy" } else { "local" }, error)
    });
    (kind, message.to_owned())
}

/// Merges the editor's unsaved text with a newer file; `None` when both changed the same lines.
pub fn merge(base: &str, ours: &str, theirs: &str) -> Option<String> {
    match merge3(base, ours, theirs) {
        Merge3Result::Clean(text) => Some(text),
        Merge3Result::Conflict { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::path::PathBuf;

    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("plinth-mobile-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// In-memory stand-in for the sync server.
    #[derive(Default)]
    struct Server {
        objects: RefCell<HashMap<String, Vec<u8>>>,
        version: Cell<u32>,
        reject_next: Cell<bool>,
    }

    impl Server {
        fn handle(&self, request: Request<'_>) -> Reply {
            let reply = |status, etag, body| Reply { status, etag, body };
            let mut objects = self.objects.borrow_mut();
            let version = self.version.get();
            match request.method {
                "PUT" if request.key == "manifest.json" => {
                    let stale = request.if_match.is_some_and(|e| e != version.to_string());
                    if stale || self.reject_next.take() {
                        return reply(412, None, Vec::new());
                    }
                    self.version.set(version + 1);
                    objects.insert(request.key.to_owned(), request.body.to_vec());
                    reply(204, Some((version + 1).to_string()), Vec::new())
                }
                "PUT" => {
                    objects.insert(request.key.to_owned(), request.body.to_vec());
                    reply(201, None, Vec::new())
                }
                _ => match objects.get(request.key) {
                    Some(body) => reply(200, Some(version.to_string()), body.clone()),
                    None => reply(404, None, Vec::new()),
                },
            }
        }
    }

    #[test]
    fn cloud_round_trips_scale_with_new_content() {
        let server = Server::default();
        let (root, state) = (temp("traffic"), temp("traffic-state"));
        let run = || {
            let methods = std::cell::RefCell::new(Vec::new());
            let result = sync(&root, &state, "https://traffic/v", |r| {
                methods.borrow_mut().push(r.method.to_owned());
                server.handle(r)
            });
            assert_eq!(result.error, None);
            methods.into_inner()
        };
        std::fs::write(root.join("a.md"), "one").unwrap();
        assert_eq!(run(), ["GET", "PUT", "PUT"]);
        assert_eq!(run(), ["GET"]);
        std::fs::rename(root.join("a.md"), root.join("b.md")).unwrap();
        assert_eq!(run(), ["GET", "PUT"]);
        std::fs::write(root.join("large.bin"), vec![1; 65536]).unwrap();
        assert_eq!(run(), ["GET", "HEAD", "PUT", "PUT"]);
    }

    #[test]
    fn two_phones_merge_through_the_server_and_retry_a_lost_race() {
        let server = Server::default();
        let (a, b) = (temp("a"), temp("b"));
        let (a_state, b_state) = (temp("a-state"), temp("b-state"));
        let run =
            |root: &Path, state: &Path| sync(root, state, "https://x/v", |r| server.handle(r));

        std::fs::write(a.join("筆記.md"), "一\n\n二\n").unwrap();
        assert_eq!(run(&a, &a_state), Outcome::default());
        assert!(run(&b, &b_state).local_changed);

        std::fs::write(a.join("筆記.md"), "一 A\n\n二\n").unwrap();
        std::fs::write(b.join("筆記.md"), "一\n\n二 B\n").unwrap();
        run(&a, &a_state);
        server.reject_next.set(true);
        assert_eq!(run(&b, &b_state).error, None);
        run(&a, &a_state);
        for root in [&a, &b] {
            let text = std::fs::read_to_string(root.join("筆記.md")).unwrap();
            assert_eq!(text, "一 A\n\n二 B\n");
        }
    }

    #[test]
    fn moving_the_folder_keeps_deletions() {
        let server = Server::default();
        let (old, state) = (temp("old-container"), temp("container-state"));
        std::fs::write(old.join("a.md"), "a").unwrap();
        std::fs::write(old.join("b.md"), "b").unwrap();
        sync(&old, &state, "v", |r| server.handle(r));

        let new = temp("new-container");
        std::fs::write(new.join("a.md"), "a").unwrap();
        assert_eq!(sync(&new, &state, "v", |r| server.handle(r)).error, None);
        assert!(!new.join("b.md").exists(), "b.md was deleted on the phone");
    }

    #[test]
    fn notes_deleted_elsewhere_go_to_the_trash() {
        let server = Server::default();
        let (a, b) = (temp("del-a"), temp("del-b"));
        let (a_state, b_state) = (temp("del-a-state"), temp("del-b-state"));
        std::fs::create_dir_all(a.join("日記")).unwrap();
        std::fs::write(a.join("日記/x.md"), "x").unwrap();
        std::fs::write(a.join("y.md"), "y").unwrap();
        sync(&a, &a_state, "v", |r| server.handle(r));
        sync(&b, &b_state, "v", |r| server.handle(r));
        std::fs::remove_file(a.join("日記/x.md")).unwrap();
        sync(&a, &a_state, "v", |r| server.handle(r));
        assert!(sync(&b, &b_state, "v", |r| server.handle(r)).local_changed);
        assert!(!b.join("日記/x.md").exists());
        let item = std::fs::read_dir(b_state.join("Trash"))
            .unwrap()
            .next()
            .unwrap();
        let kept = item.unwrap().path().join("日記/x.md");
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "x");
    }

    #[test]
    fn changes_of_a_failed_attempt_are_reported() {
        let server = Server::default();
        let (a, b) = (temp("retry-a"), temp("retry-b"));
        let (a_state, b_state) = (temp("retry-a-state"), temp("retry-b-state"));
        std::fs::write(a.join("a.md"), "a").unwrap();
        sync(&a, &a_state, "v", |r| server.handle(r));
        // Downloads a.md, then loses the race for the manifest; the second attempt downloads nothing.
        std::fs::write(b.join("b.md"), "b").unwrap();
        server.reject_next.set(true);
        let outcome = sync(&b, &b_state, "v", |r| server.handle(r));
        assert_eq!((outcome.error, outcome.local_changed), (None, true));
    }

    #[test]
    fn failures_are_classified() {
        let (root, state) = (temp("fail"), temp("fail-state"));
        std::fs::write(root.join("a.md"), "a").unwrap();
        for (status, kind) in [
            (0, "offline"),
            (401, "unauthorized"),
            (500, "server"),
            (412, "busy"),
        ] {
            let outcome = sync(&root, &state, "x", |_| Reply {
                status,
                ..Reply::default()
            });
            assert_eq!(outcome.error, Some(kind));
        }
        assert_eq!(std::fs::read_to_string(root.join("a.md")).unwrap(), "a");
    }

    #[test]
    fn merge_reports_overlapping_edits() {
        assert_eq!(
            merge("a\nb\n", "a1\nb\n", "a\nb2\n").as_deref(),
            Some("a1\nb2\n")
        );
        assert_eq!(merge("a\n", "b\n", "c\n"), None);
    }
}
