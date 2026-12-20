//! 工作区 BYOS / Git / E2EE 多端同步编排与系统云盘互斥守卫。

#[cfg(not(target_arch = "wasm32"))]
mod curl;
#[cfg(not(target_arch = "wasm32"))]
mod git;
#[cfg(not(target_arch = "wasm32"))]
mod github;
#[cfg(not(target_arch = "wasm32"))]
mod s3;
#[cfg(not(target_arch = "wasm32"))]
mod webdav;

use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

#[cfg(not(target_arch = "wasm32"))]
use plinth_config::sync::{
    CredentialStore, FolderSyncProfile, LOCAL_CHANGED, SyncChannelKind, SyncCredentials,
    SyncOptions, SyncSummary, e2ee::derive_master_key, sync_workspace,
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
    failing: bool,
}

/// 后台工作区同步完成后的结果。
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
pub(crate) struct SyncOutcome {
    root: PathBuf,
    /// 自动触发的同步：没有需要用户知道的事就不提示。
    quiet: bool,
    kind: SyncOutcomeKind,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug)]
enum SyncOutcomeKind {
    Git(Result<String, String>),
    Remote {
        profile: FolderSyncProfile,
        result: Result<SyncSummary, String>,
    },
}

#[cfg(not(target_arch = "wasm32"))]
struct RemoteSyncJob {
    root: PathBuf,
    state_dir: PathBuf,
    policy: plinth_config::SyncConflictPolicy,
    profile: FolderSyncProfile,
    cred: SyncCredentials,
    key: Option<[u8; 32]>,
}

#[cfg(not(target_arch = "wasm32"))]
enum SyncJob {
    Git { root: PathBuf },
    Remote(Box<RemoteSyncJob>),
}

#[cfg(not(target_arch = "wasm32"))]
fn run_sync_job(job: SyncJob, quiet: bool) -> SyncOutcome {
    match job {
        SyncJob::Git { root } => SyncOutcome {
            kind: SyncOutcomeKind::Git(git::sync_git_repo(&root)),
            root,
            quiet,
        },
        SyncJob::Remote(job) => {
            let RemoteSyncJob {
                root,
                state_dir,
                policy,
                profile,
                cred,
                key,
            } = *job;
            let options = SyncOptions {
                key: key.as_ref(),
                conflict_policy: policy,
                discard: &crate::system::move_to_trash,
            };
            let result: Result<SyncSummary, String> = match profile.channel {
                SyncChannelKind::S3 => s3::S3Store::from_profile(&profile, &cred)
                    .and_then(|store| sync_workspace(&root, &state_dir, &store, &options)),
                SyncChannelKind::WebDav => webdav::WebDavStore::from_profile(&profile, &cred)
                    .and_then(|store| sync_workspace(&root, &state_dir, &store, &options)),
                SyncChannelKind::GithubApi => github::GithubApiStore::from_profile(&profile, &cred)
                    .and_then(|store| sync_workspace(&root, &state_dir, &store, &options)),
                SyncChannelKind::GitLocal => unreachable!(),
            };
            SyncOutcome {
                root,
                quiet,
                kind: SyncOutcomeKind::Remote { profile, result },
            }
        }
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
    /// 打开或生成 `<config_dir>/sync-profiles.json` 供用户配置 S3 / `WebDAV` / GitHub 同步绑定。
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn open_sync_profiles_file(&mut self) {
        let Some(path) = plinth_config::sync::sync_profiles_path() else {
            self.notify(NoticeKind::Error, t!("sync-profiles-unavailable"));
            return;
        };
        if !plinth_backend::fs::exists(&path)
            && let Err(error) = self.sync_profiles.save_to(&path)
        {
            self.notify(
                NoticeKind::Error,
                t!("sync-failed", error = error.to_string()),
            );
            return;
        }
        if self.settings.standalone {
            self.link
                .shared
                .request(crate::plinth::Request::SettingsOpenFile(path));
        } else {
            self.close_settings();
            self.open_path(&path);
        }
    }

    /// 对当前打开的工作区执行一轮同步（尊重系统云盘互斥拦截与 E2EE 配置）。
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

            let job = if let Some(profile) = self.sync_profiles.for_folder(&root).cloned() {
                if !profile.enabled {
                    self.notify(NoticeKind::Warning, t!("sync-disabled"));
                    return;
                }
                if profile.channel == SyncChannelKind::GitLocal {
                    SyncJob::Git { root }
                } else {
                    match self.remote_sync_job(root, profile) {
                        Ok(job) => job,
                        Err(reason) => {
                            self.notify(NoticeKind::Warning, reason);
                            return;
                        }
                    }
                }
            } else if git::is_git_repo(&root) {
                SyncJob::Git { root }
            } else {
                self.notify(NoticeKind::Warning, t!("sync-not-configured"));
                return;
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

    /// 准备一次远端同步：读取凭据，开启加密时派生密钥。
    #[cfg(not(target_arch = "wasm32"))]
    fn remote_sync_job(
        &self,
        root: PathBuf,
        profile: FolderSyncProfile,
    ) -> Result<SyncJob, String> {
        let cred = CredentialStore::load()
            .get(&root)
            .cloned()
            .unwrap_or_default();
        let key = if profile.e2ee_enabled {
            let pass = (cred.e2ee_passphrase.as_deref())
                .filter(|s| !s.is_empty())
                .ok_or_else(|| t!("sync-e2ee-passphrase-missing").to_owned())?;
            let salt = format!("plinth:{}", profile.bucket_or_repo);
            Some(derive_master_key(pass, salt.as_bytes()))
        } else {
            None
        };
        let state_dir = plinth_config::state_path()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .ok_or_else(|| t!("sync-profiles-unavailable").to_owned())?;
        Ok(SyncJob::Remote(Box::new(RemoteSyncJob {
            root,
            state_dir,
            policy: self.config.sync_conflict_policy.unwrap_or_default(),
            profile,
            cred,
            key,
        })))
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
        if validate_sync_binding(&root).is_err() {
            return;
        }
        let Ok(job) = self.remote_sync_job(root, profile) else {
            return;
        };
        self.tasks.syncing = true;
        plinth_editor::background::spawn_blocking(move || {
            let outcome = run_sync_job(job, true);
            let _ = proxy.send_event(UserEvent::SyncDone(Box::new(outcome)));
        });
    }

    /// 当前工作区中已启用的远端绑定。Git 通道会产生提交，只在用户要求时同步。
    #[cfg(not(target_arch = "wasm32"))]
    fn auto_sync_profile(&self) -> Option<(PathBuf, FolderSyncProfile)> {
        let root = self.editor.root()?;
        let profile = self.sync_profiles.for_folder(root)?;
        (profile.enabled && profile.channel != SyncChannelKind::GitLocal)
            .then(|| (root.to_path_buf(), profile.clone()))
    }

    /// 自动同步失败时只在第一次提示；传输期间本地又有保存属于正常情况，下一轮会重试。
    #[cfg(not(target_arch = "wasm32"))]
    fn report_auto_sync_failure(&mut self, error: &str) {
        if error.starts_with(LOCAL_CHANGED) {
            return;
        }
        if !std::mem::replace(&mut self.tasks.auto_sync.failing, true) {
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
        match outcome.kind {
            SyncOutcomeKind::Git(Ok(msg)) => {
                self.flash(msg);
                if same_root {
                    self.after_workspace_sync();
                }
            }
            SyncOutcomeKind::Git(Err(error)) => {
                self.notify(NoticeKind::Error, t!("sync-failed", error = error));
            }
            SyncOutcomeKind::Remote {
                mut profile,
                result: Ok(summary),
            } => {
                profile.last_synced_unix = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .ok()
                    .map(|d| d.as_secs());
                self.tasks.auto_sync.failing = false;
                self.sync_profiles.upsert(profile);
                if let Some(path) = plinth_config::sync::sync_profiles_path() {
                    let _ = self.sync_profiles.save_to(&path);
                }
                let local_changes =
                    summary.downloaded + summary.merged + summary.deleted_local + summary.conflicts;
                if !outcome.quiet || summary.conflicts > 0 {
                    self.report_sync_summary(&summary);
                }
                if same_root && (!outcome.quiet || local_changes > 0) {
                    self.after_workspace_sync();
                }
            }
            SyncOutcomeKind::Remote {
                result: Err(error), ..
            } if outcome.quiet => {
                self.report_auto_sync_failure(&error);
            }
            SyncOutcomeKind::Remote {
                result: Err(error), ..
            } => {
                self.notify(NoticeKind::Error, t!("sync-failed", error = error));
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn after_workspace_sync(&mut self) {
        self.check_disk();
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
