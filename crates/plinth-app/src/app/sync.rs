//! Personal cloud transport. Local workspaces never run remote jobs.

#[cfg(not(target_arch = "wasm32"))]
mod curl;
#[cfg(not(target_arch = "wasm32"))]
mod webdav;

use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

#[cfg(not(target_arch = "wasm32"))]
use plinth_config::sync::{
    CredentialStore, FolderSyncProfile, LOCAL_CHANGED, SyncCredentials, SyncOptions, SyncSummary,
    sync_workspace,
};
use plinth_i18n::t;
#[cfg(not(target_arch = "wasm32"))]
use web_time::{Duration, Instant};

use crate::app::App;
#[cfg(not(target_arch = "wasm32"))]
use crate::app::{NoticeKind, UserEvent};

/// 窗口有焦点时自动同步的间隔。
#[cfg(not(target_arch = "wasm32"))]
const AUTO_SYNC_INTERVAL: Duration = Duration::from_secs(60);

/// 自动同步的状态。
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
pub(crate) struct AutoSync {
    /// 上一次同步开始或结束的时刻。
    last: Option<Instant>,
    /// 最近一次自动同步失败，已经提示过。
    failure: Option<String>,
    /// Files that the user was already told are too large to sync.
    oversized: Vec<String>,
}

/// 后台工作区同步完成后的结果。
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
pub(crate) struct SyncOutcome {
    root: PathBuf,
    /// 自动触发的同步：没有需要用户知道的事就不提示。
    quiet: bool,
    profile: FolderSyncProfile,
    result: Result<SyncSummary, String>,
}

#[cfg(not(target_arch = "wasm32"))]
struct RemoteSyncJob {
    root: PathBuf,
    state_dir: PathBuf,
    policy: plinth_config::SyncConflictPolicy,
    profile: FolderSyncProfile,
    cred: SyncCredentials,
}

#[cfg(not(target_arch = "wasm32"))]
fn run_sync_job(job: RemoteSyncJob, quiet: bool) -> SyncOutcome {
    let RemoteSyncJob {
        root,
        state_dir,
        policy,
        profile,
        cred,
    } = job;
    let options = SyncOptions {
        key: None,
        conflict_policy: policy,
        discard: &crate::system::move_to_trash,
    };
    let result = webdav::WebDavStore::from_profile(&profile, &cred)
        .and_then(|store| sync_workspace(&root, &state_dir, &store, &options));
    SyncOutcome {
        root,
        quiet,
        profile,
        result,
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
        #[cfg(target_arch = "wasm32")]
        {
            self.flash(t!("sync-web-unsupported"));
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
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
                plinth_editor::background::spawn_blocking(move || {
                    let outcome = run_sync_job(job, false);
                    let _ = proxy.send_event(UserEvent::SyncDone(Box::new(outcome)));
                });
            } else {
                self.finish_sync_workspace(run_sync_job(job, false));
            }
        }
    }

    /// Load credentials for the personal vault only.
    #[cfg(not(target_arch = "wasm32"))]
    fn remote_sync_job(
        &self,
        root: PathBuf,
        profile: FolderSyncProfile,
    ) -> Result<RemoteSyncJob, String> {
        let cred = CredentialStore::load()
            .get(&root)
            .cloned()
            .unwrap_or_default();
        let state_dir = plinth_config::state_path()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .ok_or_else(|| t!("sync-profiles-unavailable").to_owned())?;
        Ok(RemoteSyncJob {
            root,
            state_dir,
            policy: self.config.sync_conflict_policy.unwrap_or_default(),
            profile,
            cred,
        })
    }

    /// 事件循环空闲时调用：窗口有焦点时每隔 [`AUTO_SYNC_INTERVAL`] 在后台同步一次已启用的远端
    /// 绑定，取回其他设备的改动。返回下一次需要调用的时刻。
    #[cfg(not(target_arch = "wasm32"))]
    pub(in crate::app) fn auto_sync_tick(&mut self, now: Instant) -> Option<Instant> {
        if !self.window.focused {
            return None;
        }
        if let Some(due) = self.tasks.auto_sync.last.map(|at| at + AUTO_SYNC_INTERVAL)
            && now < due
        {
            return self.auto_sync_profile().map(|_| due);
        }
        self.auto_sync(now);
        self.auto_sync_profile().map(|_| now + AUTO_SYNC_INTERVAL)
    }

    /// 在后台同步当前工作区；没有启用远端绑定或正在同步时什么也不做。
    #[cfg(not(target_arch = "wasm32"))]
    pub(in crate::app) fn auto_sync(&mut self, now: Instant) {
        let Some(proxy) = self.link.proxy.clone() else {
            return;
        };
        if self.tasks.syncing {
            return;
        }
        let Some((root, profile)) = self.auto_sync_profile() else {
            return;
        };
        self.tasks.auto_sync.last = Some(now);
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
        plinth_editor::background::spawn_blocking(move || {
            let outcome = run_sync_job(job, true);
            let _ = proxy.send_event(UserEvent::SyncDone(Box::new(outcome)));
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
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
        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.tasks.syncing {
                return Some(t!("cloud-syncing").to_owned());
            }
            if let Some(reason) = &self.tasks.auto_sync.failure {
                return Some(t!("cloud-retry", reason = reason.as_str()));
            }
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
        #[cfg(not(target_arch = "wasm32"))]
        return !self.tasks.syncing
            && self.tasks.auto_sync.failure.is_some()
            && self
                .editor
                .root()
                .is_some_and(|root| self.configured_cloud().as_deref() == Some(root));
        #[cfg(target_arch = "wasm32")]
        false
    }

    /// 自动同步失败时只在第一次提示；传输期间本地又有保存属于正常情况，下一轮会重试。
    #[cfg(not(target_arch = "wasm32"))]
    fn report_sync_failure(&mut self, error: &str, quiet: bool) {
        if error.starts_with(LOCAL_CHANGED) {
            return;
        }
        let reason = if error.contains("401") || error.contains("403") {
            t!("cloud-auth-error")
        } else if error.contains("curl:") {
            t!("cloud-network-error")
        } else if error.contains("HTTP") {
            t!("cloud-server-error")
        } else {
            t!("cloud-local-error")
        };
        let previous = self.tasks.auto_sync.failure.replace(reason.to_owned());
        if !quiet || previous.as_deref() != Some(reason) {
            self.notify(
                NoticeKind::Warning,
                t!("sync-failed", error = error.to_owned()),
            );
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(in crate::app) fn finish_sync_workspace(&mut self, outcome: SyncOutcome) {
        self.tasks.syncing = false;
        self.tasks.auto_sync.last = Some(Instant::now());
        let same_root = self.editor.root() == Some(outcome.root.as_path());
        let mut profile = outcome.profile;
        // A server change or disconnect while a request was in flight must win.
        if self.sync_profiles.for_folder(&outcome.root) != Some(&profile) {
            return;
        }
        match outcome.result {
            Ok(summary) => {
                profile.last_synced_unix = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .ok()
                    .map(|d| d.as_secs());
                self.tasks.auto_sync.failure = None;
                self.sync_profiles.upsert(profile);
                if let Some(path) = plinth_config::sync::sync_profiles_path() {
                    let _ = self.sync_profiles.save_to(&path);
                }
                let local_changes =
                    summary.downloaded + summary.merged + summary.deleted_local + summary.conflicts;
                if !outcome.quiet || summary.conflicts > 0 {
                    self.report_sync_summary(&summary);
                }
                if !summary.oversized.is_empty()
                    && (!outcome.quiet || self.tasks.auto_sync.oversized != summary.oversized)
                {
                    let names = summary.oversized.join(", ");
                    self.notify(NoticeKind::Warning, t!("cloud-oversized", names = names));
                }
                self.tasks.auto_sync.oversized = summary.oversized;
                if same_root && (!outcome.quiet || local_changes > 0) {
                    self.after_workspace_sync();
                }
            }
            Err(error) => self.report_sync_failure(&error, outcome.quiet),
        }
        self.request_redraw();
    }

    #[cfg(not(target_arch = "wasm32"))]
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

    #[cfg(not(target_arch = "wasm32"))]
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
