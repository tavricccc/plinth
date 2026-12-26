//! Personal cloud transport. Local workspaces never run remote jobs.

pub(crate) mod curl;
mod webdav;

use std::path::Path;
use std::path::PathBuf;

use dayleaf_config::sync::cloud::{Failure, classify};
use dayleaf_config::sync::pictures::{self, Swept};
use dayleaf_config::sync::{
    CredentialStore, FolderSyncProfile, RemoteStore, SyncCredentials, SyncOptions, SyncSummary,
    baseline_path, sync_with_retries,
};
use dayleaf_i18n::t;
use std::time::{Duration, Instant};

use crate::app::App;
use crate::app::{NoticeKind, UserEvent};

/// 窗口有焦点时自动同步的间隔。
const AUTO_SYNC_INTERVAL: Duration = Duration::from_secs(60);

/// Wait after a change in the library, so that many changes in a row make one sync.
const AUTO_SYNC_DELAY: Duration = Duration::from_secs(3);

/// 自动同步的状态。
#[derive(Default)]
pub(crate) struct AutoSync {
    /// 上一次同步开始或结束的时刻。
    last: Option<Instant>,
    /// When to sync next because something changed here, with or without the focus.
    due: Option<Instant>,
    /// 最近一次自动同步失败，已经提示过。
    failure: Option<String>,
    /// Files that the user was already told are too large to sync.
    oversized: Vec<String>,
    /// Files that the user was already told could not be synced for another reason.
    blocked: Vec<String>,
}

impl AutoSync {
    /// When the next sync is due, if there is a reason for one.
    fn next(&self, now: Instant, focused: bool) -> Option<Instant> {
        let regular = focused.then(|| self.last.map_or(now, |at| at + AUTO_SYNC_INTERVAL));
        regular.into_iter().chain(self.due).min()
    }
}

/// Whether a change of `path` concerns the sync of `root`. Locks and caches change all the time.
fn is_synced(root: &Path, path: &Path) -> bool {
    path.strip_prefix(root).is_ok_and(|rel| {
        !rel.starts_with(".dayleaf/cache")
            && !rel.starts_with(".dayleaf/locks")
            && rel.extension().is_none_or(|ext| ext != "tmp")
    })
}

/// 后台工作区同步完成后的结果。
#[derive(Debug)]
pub(crate) struct SyncOutcome {
    root: PathBuf,
    /// 自动触发的同步：没有需要用户知道的事就不提示。
    quiet: bool,
    profile: FolderSyncProfile,
    /// What was done, even if the sync failed in the end.
    summary: SyncSummary,
    result: Result<(), String>,
    /// Pictures that went to the trash because no note uses them, or came back.
    swept: Swept,
}

struct RemoteSyncJob {
    root: PathBuf,
    state_dir: PathBuf,
    policy: dayleaf_config::SyncConflictPolicy,
    profile: FolderSyncProfile,
    cred: SyncCredentials,
    /// Texts of the open notes, which may not be saved yet.
    open: Vec<String>,
}

fn run_sync_job(job: RemoteSyncJob, quiet: bool) -> SyncOutcome {
    let RemoteSyncJob {
        root,
        state_dir,
        policy,
        profile,
        cred,
        open,
    } = job;
    let options = SyncOptions {
        key: None,
        conflict_policy: policy,
        discard: &crate::system::move_to_trash,
    };
    let mut summary = SyncSummary::default();
    let result = webdav::WebDavStore::from_profile(&profile, &cred).and_then(|store| {
        let baseline = baseline_path(&root, &state_dir, &store.identity());
        sync_with_retries(&root, &baseline, &store, &options, &mut summary)
    });
    // Every note has to be here before its pictures can count as unused.
    let complete =
        result.is_ok() && summary.blocked.is_empty() && summary.skipped_placeholders == 0;
    let swept = complete
        .then(|| pictures::sweep(&root, &open).ok())
        .flatten()
        .unwrap_or_default();
    SyncOutcome {
        root,
        quiet,
        profile,
        summary,
        result,
        swept,
    }
}

/// 强制校验本地路径 `path` 是否允许绑定内置远端同步：
/// 一旦检测到目录已处于 iCloud / `OneDrive` / Dropbox / Google Drive 等系统云盘客户端托管之下，
/// 硬性拦截并返回面向用户的解释原因，严防双重同步互咬。
///
/// # Errors
///
/// 目录受系统云盘客户端托管时返回互斥禁止提示。
pub(crate) fn validate_sync_binding(path: &Path) -> Result<(), String> {
    let provider = crate::system::detect_sync_provider(path);
    if provider.is_system_managed() {
        return Err(t!("sync-double-sync-blocked", provider = provider.label()));
    }
    Ok(())
}

impl App {
    /// Start a sync after saving the server settings.
    pub(crate) fn sync_active_workspace(&mut self) {
        if self.tasks.syncing {
            self.flash(t!("sync-in-progress"));
            return;
        }
        let Some(root) = self.editor.root().map(Path::to_path_buf) else {
            self.notify(NoticeKind::Warning, t!("sync-no-workspace"));
            return;
        };
        if let Err(reason) = validate_sync_binding(&root) {
            self.notify(NoticeKind::Warning, reason);
            return;
        }

        let Some((root, profile)) = self.auto_sync_profile() else {
            return;
        };
        let job = match self.remote_sync_job(root, profile) {
            Ok(job) => job,
            Err(reason) => {
                self.notify(NoticeKind::Warning, reason);
                return;
            }
        };

        if let Some(proxy) = self.link.proxy.clone() {
            self.tasks.syncing = true;
            self.flash(t!("sync-started"));
            dayleaf_editor::background::spawn_blocking(move || {
                let outcome = run_sync_job(job, false);
                let _ = proxy.send_event(UserEvent::SyncDone(Box::new(outcome)));
            });
        } else {
            self.finish_sync_workspace(run_sync_job(job, false));
        }
    }

    /// Load credentials for the personal vault only.
    fn remote_sync_job(
        &self,
        root: PathBuf,
        profile: FolderSyncProfile,
    ) -> Result<RemoteSyncJob, String> {
        let cred = CredentialStore::load()
            .get(&root)
            .cloned()
            .unwrap_or_default();
        let state_dir = dayleaf_config::state_path()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .ok_or_else(|| t!("sync-profiles-unavailable").to_owned())?;
        Ok(RemoteSyncJob {
            root,
            state_dir,
            policy: self.config.sync_conflict_policy.unwrap_or_default(),
            profile,
            cred,
            open: (self.editor.documents.iter())
                .filter_map(|doc| Some(doc.text().rope()?.to_string()))
                .collect(),
        })
    }

    /// 事件循环空闲时调用：窗口有焦点时每隔 [`AUTO_SYNC_INTERVAL`] 在后台同步一次已启用的远端
    /// 绑定，取回其他设备的改动；本机有改动时由 [`App::sync_soon`] 提前。返回下一次需要调用的时刻。
    pub(in crate::app) fn auto_sync_tick(&mut self, now: Instant) -> Option<Instant> {
        // The end of the running sync wakes the event loop.
        if self.tasks.syncing || self.link.proxy.is_none() {
            return None;
        }
        let due = self.tasks.auto_sync.next(now, self.window.focused)?;
        self.auto_sync_profile()?;
        if now < due {
            return Some(due);
        }
        self.auto_sync(now);
        None
    }

    /// Syncs in a moment, because `paths` in the open folder changed. `None` stands for any path.
    pub(in crate::app) fn sync_soon(&mut self, paths: Option<&[PathBuf]>) {
        let Some(root) = self.editor.root() else {
            return;
        };
        if paths.is_none_or(|paths| paths.iter().any(|path| is_synced(root, path))) {
            self.tasks.auto_sync.due = Some(Instant::now() + AUTO_SYNC_DELAY);
        }
    }

    /// 在后台同步当前工作区；没有启用远端绑定或正在同步时什么也不做。
    pub(in crate::app) fn auto_sync(&mut self, now: Instant) {
        let Some(proxy) = self.link.proxy.clone() else {
            return;
        };
        if self.tasks.syncing {
            // The running sync may have read the files before they changed.
            self.tasks.auto_sync.due = Some(now);
            return;
        }
        let Some((root, profile)) = self.auto_sync_profile() else {
            return;
        };
        self.tasks.auto_sync.last = Some(now);
        self.tasks.auto_sync.due = None;
        let job =
            match validate_sync_binding(&root).and_then(|()| self.remote_sync_job(root, profile)) {
                Ok(job) => job,
                Err(error) => {
                    self.report_sync_failure(&error, true);
                    return;
                }
            };
        self.tasks.syncing = true;
        self.request_redraw();
        dayleaf_editor::background::spawn_blocking(move || {
            let outcome = run_sync_job(job, true);
            let _ = proxy.send_event(UserEvent::SyncDone(Box::new(outcome)));
        });
    }

    pub(in crate::app) fn auto_sync_profile(&self) -> Option<(PathBuf, FolderSyncProfile)> {
        let root = self.configured_cloud()?;
        if self.editor.root() != Some(root.as_path()) {
            return None;
        }
        let profile = self.sync_profiles.for_folder(&root)?.clone();
        Some((root, profile))
    }

    /// Show status only for the active cloud library, never for a local folder.
    pub(crate) fn cloud_sync_label(&self) -> Option<String> {
        let root = self.configured_cloud()?;
        if self.editor.root() != Some(root.as_path()) {
            return None;
        }
        if self.tasks.syncing {
            return Some(t!("cloud-syncing").to_owned());
        }
        if let Some(reason) = &self.tasks.auto_sync.failure {
            return Some(t!("cloud-retry", reason = reason.as_str()));
        }
        let secs = self.sync_profiles.for_folder(&root)?.last_synced_unix?;
        let (year, month, day, h, m, _) = crate::system::local_time_from_secs(secs as i64);
        let (y, mo, d, ..) = crate::system::local_time();
        let time = if (year, month, day) == (y, mo, d) {
            format!("{h:02}:{m:02}")
        } else {
            format!("{year}/{month:02}/{day:02} {h:02}:{m:02}")
        };
        Some(t!("cloud-synced", time = time.as_str()))
    }

    pub(crate) fn cloud_retry_available(&self) -> bool {
        !self.tasks.syncing
            && self.tasks.auto_sync.failure.is_some()
            && self
                .editor
                .root()
                .is_some_and(|root| self.configured_cloud().as_deref() == Some(root))
    }

    /// 自动同步失败时只在第一次提示；传输期间文件一直在变属于正常情况，稍后再试。
    fn report_sync_failure(&mut self, error: &str, quiet: bool) {
        let (kind, error) = classify(error);
        let reason = match kind {
            Failure::Busy => {
                self.tasks.auto_sync.due = Some(Instant::now() + AUTO_SYNC_DELAY);
                return;
            }
            Failure::Unauthorized => t!("cloud-auth-error"),
            Failure::Offline => t!("cloud-network-error"),
            Failure::Server => t!("cloud-server-error"),
            Failure::Local => t!("cloud-local-error"),
        };
        let previous = self.tasks.auto_sync.failure.replace(reason.to_owned());
        if !quiet || previous.as_deref() != Some(reason) {
            self.notify(
                NoticeKind::Warning,
                t!("sync-failed", error = error.to_owned()),
            );
        }
    }

    pub(in crate::app) fn finish_sync_workspace(&mut self, outcome: SyncOutcome) {
        self.tasks.syncing = false;
        self.tasks.auto_sync.last = Some(Instant::now());
        let same_root = self.editor.root() == Some(outcome.root.as_path());
        let summary = outcome.summary;
        if same_root && outcome.swept.any() {
            self.sync_soon(None);
        }
        // A sync that failed half way may have changed files as well.
        if same_root
            && (summary.local_changed()
                || outcome.swept.any()
                || (!outcome.quiet && outcome.result.is_ok()))
        {
            self.after_workspace_sync();
        }
        let mut profile = outcome.profile;
        // A server change or disconnect while a request was in flight must win.
        if self.sync_profiles.for_folder(&outcome.root) != Some(&profile) {
            return;
        }
        match outcome.result {
            Ok(()) => {
                profile.last_synced_unix = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .ok()
                    .map(|d| d.as_secs());
                self.tasks.auto_sync.failure = None;
                self.sync_profiles.upsert(profile);
                if let Some(path) = dayleaf_config::sync::sync_profiles_path() {
                    let _ = self.sync_profiles.save_to(&path);
                }
                if !outcome.quiet || summary.conflicts > 0 {
                    self.report_sync_summary(&summary);
                }
                if !summary.oversized.is_empty()
                    && (!outcome.quiet || self.tasks.auto_sync.oversized != summary.oversized)
                {
                    let names = summary.oversized.join(", ");
                    self.notify(NoticeKind::Warning, t!("cloud-oversized", names = names));
                }
                if !summary.blocked.is_empty()
                    && (!outcome.quiet || self.tasks.auto_sync.blocked != summary.blocked)
                {
                    let names = summary.blocked.join(", ");
                    self.notify(NoticeKind::Warning, t!("cloud-blocked", names = names));
                }
                self.tasks.auto_sync.oversized = summary.oversized;
                self.tasks.auto_sync.blocked = summary.blocked;
            }
            Err(error) => self.report_sync_failure(&error, outcome.quiet),
        }
        self.request_redraw();
    }

    fn after_workspace_sync(&mut self) {
        self.check_disk();
        self.invalidate_flat_notes();
        if let Some(ws) = self.editor.workspace.as_mut() {
            ws.refresh();
        }
        if self.library_shown() {
            self.refresh_library();
        }
        self.request_redraw();
    }

    fn report_sync_summary(&mut self, summary: &SyncSummary) {
        let up = summary.uploaded.to_string();
        let down = summary.downloaded.to_string();
        let merged = summary.merged.to_string();
        if summary.conflicts > 0 || !summary.case_collisions.is_empty() {
            let conflicts = summary.conflicts.to_string();
            let collisions = summary.case_collisions.len().to_string();
            self.notify(
                NoticeKind::Warning,
                t!(
                    "sync-done-warnings",
                    up = up.as_str(),
                    down = down.as_str(),
                    merged = merged.as_str(),
                    conflicts = conflicts.as_str(),
                    collisions = collisions.as_str()
                ),
            );
        } else {
            self.flash(t!(
                "sync-done",
                up = up.as_str(),
                down = down.as_str(),
                merged = merged.as_str()
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_are_synced_soon_even_without_the_focus() {
        let now = Instant::now();
        let mut sync = AutoSync::default();
        assert_eq!(sync.next(now, true), Some(now));
        assert_eq!(sync.next(now, false), None);
        sync.last = Some(now);
        assert_eq!(sync.next(now, true), Some(now + AUTO_SYNC_INTERVAL));
        sync.due = Some(now + AUTO_SYNC_DELAY);
        for focused in [true, false] {
            assert_eq!(sync.next(now, focused), sync.due);
        }
    }

    #[test]
    fn only_synced_files_start_a_sync() {
        let root = Path::new("vault");
        for (path, synced) in [
            ("vault/a.md", true),
            ("vault/.dayleaf/trash/1/a.md", true),
            ("vault/.dayleaf/locks/a", false),
            ("vault/.dayleaf/cache/a", false),
            ("vault/.a.md.1.tmp", false),
            ("elsewhere/a.md", false),
        ] {
            assert_eq!(is_synced(root, Path::new(path)), synced, "{path}");
        }
    }
}
