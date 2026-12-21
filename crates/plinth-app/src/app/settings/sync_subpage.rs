//! 「同步 › 同步通道配置」二级页面状态、互斥校验与表单写回逻辑。

use std::path::{Path, PathBuf};

#[cfg(not(test))]
use plinth_config::sync::CredentialStore;
use plinth_config::sync::{FolderSyncProfile, SyncChannelKind, SyncCredentials};
use plinth_i18n::t;

use crate::app::settings::ActiveSubpage;
use crate::app::{App, NoticeKind};
use crate::layout::Setting;

/// 「同步通道配置」二级页面状态（面向当前打开工作区）。
#[derive(Debug, Clone, PartialEq)]
pub struct SyncSubpageState {
    pub entry: Setting,
    /// 返回入口页时恢复的滚动位置。
    pub return_scroll: f32,
    /// 返回入口页时恢复选中的设置项。
    pub return_selected: Option<Setting>,
    /// 当前编辑对应的工作区根目录；无打开文件夹时为 `None`。
    pub workspace_root: Option<PathBuf>,
    /// 若当前工作区已处于系统云盘客户端托管之下，记录禁止叠加内置同步的说明文案。
    pub cloud_blocked_reason: Option<String>,
    /// 表单草稿，点击「保存配置」后正式写入 `SyncProfiles`。
    pub draft: FolderSyncProfile,
    /// 凭据草稿，与绑定一起保存，但写入独立的凭据文件。
    pub credentials: SyncCredentials,
}

const DEFAULT_BRANCH: &str = "main";

fn default_draft(root: Option<&Path>) -> FolderSyncProfile {
    FolderSyncProfile {
        folder: root.map_or_else(PathBuf::new, Path::to_path_buf),
        channel: SyncChannelKind::GitLocal,
        enabled: false,
        remote_url: String::new(),
        bucket_or_repo: String::new(),
        prefix_or_branch: DEFAULT_BRANCH.to_owned(),
        region: "auto".to_owned(),
        e2ee_enabled: false,
        last_synced_unix: None,
    }
}

/// 工作区已保存的凭据；测试不读取用户的凭据文件。
fn load_credentials(root: &Path) -> SyncCredentials {
    #[cfg(test)]
    {
        let _ = root;
        SyncCredentials::default()
    }
    #[cfg(not(test))]
    CredentialStore::load()
        .get(root)
        .cloned()
        .unwrap_or_default()
}

fn vault_url(input: &str) -> Option<String> {
    let input = input.trim().trim_end_matches('/');
    let server = input.strip_prefix("https://").unwrap_or(input);
    let host = server.split('/').next()?;
    if host.is_empty()
        || host.ends_with(':')
        || server.contains(['?', '#', '@', '\\'])
        || server.chars().any(|c| c.is_whitespace() || c.is_control())
        || server.contains("://")
    {
        return None;
    }
    let suffix = if server.contains('/') {
        ""
    } else {
        "/v1/vaults/default"
    };
    Some(format!("https://{server}{suffix}"))
}

impl App {
    /// 打开「同步 › 同步通道配置」二级页面。
    pub(crate) fn open_sync_subpage(&mut self) {
        self.overlays.context_menu = None;
        self.settings_leave_field();
        let workspace_root = self
            .workspace_config_root()
            .or_else(|| self.editor.root())
            .map(Path::to_path_buf);
        self.open_binding(Setting::SyncProfileForm, workspace_root);
    }

    pub(crate) fn configured_cloud(&self) -> Option<PathBuf> {
        let root = crate::cloud_root()?;
        self.sync_profiles
            .profiles
            .iter()
            .any(|profile| profile.enabled && profile.folder == root)
            .then_some(root)
    }

    pub(crate) fn open_cloud_library(&mut self) {
        if let Some(root) = self.configured_cloud()
            && self.editor.root() != Some(root.as_path())
            && plinth_backend::fs::is_dir(&root)
        {
            if !self.focus_window_with(&root) {
                self.new_window(Some(root));
            }
        } else {
            self.show_cloud_setup();
        }
    }

    pub(crate) fn show_cloud_setup(&mut self) {
        self.show_settings();
        self.settings_show_page(crate::layout::SettingsPage::Workspaces);
        self.open_cloud_server();
    }

    pub(super) fn open_cloud_server(&mut self) {
        self.settings_leave_field();
        self.open_binding(Setting::CloudServer, crate::cloud_root());
    }

    fn open_binding(&mut self, entry: Setting, workspace_root: Option<PathBuf>) {
        let return_scroll = self.settings.scroll;
        let return_selected = Some(self.settings.selected);
        let cloud_blocked_reason = workspace_root
            .as_deref()
            .and_then(|root| crate::app::sync::validate_sync_binding(root).err());
        let draft = workspace_root
            .as_deref()
            .and_then(|root| self.sync_profiles.for_folder(root).cloned())
            .unwrap_or_else(|| default_draft(workspace_root.as_deref()));

        let credentials = workspace_root
            .as_deref()
            .map(load_credentials)
            .unwrap_or_default();

        let subpage = ActiveSubpage::Sync(SyncSubpageState {
            entry,
            return_scroll,
            return_selected,
            workspace_root,
            cloud_blocked_reason,
            draft,
            credentials,
        });
        self.enter_settings_subpage(
            subpage,
            if entry == Setting::CloudServer {
                Setting::SyncFormRemoteUrl
            } else {
                Setting::SyncFormEnabled
            },
        );
    }

    /// 当前「同步通道配置」表单是否允许修改并保存（需打开本地工作区且未被系统云盘托管）。
    pub(crate) fn sync_form_can_edit(&self) -> bool {
        self.settings
            .sync_subpage()
            .is_some_and(|sub| sub.workspace_root.is_some() && sub.cloud_blocked_reason.is_none())
    }

    /// 当前工作区在 `sync-profiles.json` 中是否已保存绑定记录。
    pub(crate) fn sync_form_has_saved_profile(&self) -> bool {
        self.settings
            .sync_subpage()
            .and_then(|sub| sub.workspace_root.as_deref())
            .is_some_and(|root| self.sync_profiles.for_folder(root).is_some())
    }

    /// 返回「同步通道配置」首行展示的工作区与托管状态摘要。
    pub(crate) fn sync_form_workspace_label(&self) -> String {
        let Some(sub) = self.settings.sync_subpage() else {
            return t!("settings-sync-demo-no-workspace").to_owned();
        };
        let Some(root) = sub.workspace_root.as_deref() else {
            return t!("settings-sync-demo-no-workspace").to_owned();
        };
        let name = root
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| root.display().to_string());
        if sub.cloud_blocked_reason.is_some() {
            let provider = crate::system::detect_sync_provider(root).label();
            t!(
                "settings-sync-form-workspace-cloud",
                name = name,
                provider = provider
            )
        } else {
            name
        }
    }

    /// 修改草稿中的通道启用开关。
    pub(crate) fn set_sync_form_enabled(&mut self, on: bool) {
        if !self.sync_form_can_edit() {
            return;
        }
        if let Some(sub) = self.settings.sync_subpage_mut() {
            sub.draft.enabled = on;
            self.request_redraw();
        }
    }

    /// 修改草稿中的远端同步通道类型。
    pub(crate) fn set_sync_form_channel(&mut self, channel: SyncChannelKind) {
        if !self.sync_form_can_edit() {
            return;
        }
        if let Some(sub) = self.settings.sync_subpage_mut() {
            sub.draft.channel = channel;
            // `main` 是分支名的默认值，对 WebDAV 会变成一个不存在的子目录。
            let prefix = &mut sub.draft.prefix_or_branch;
            match channel {
                SyncChannelKind::WebDav if prefix == DEFAULT_BRANCH => prefix.clear(),
                SyncChannelKind::GitLocal | SyncChannelKind::GithubApi if prefix.is_empty() => {
                    DEFAULT_BRANCH.clone_into(prefix);
                }
                _ => {}
            }
            self.request_redraw();
        }
    }

    /// 修改草稿中的客户端 E2EE 加密开关。
    pub(crate) fn set_sync_form_e2ee(&mut self, on: bool) {
        if !self.sync_form_can_edit() {
            return;
        }
        if let Some(sub) = self.settings.sync_subpage_mut() {
            sub.draft.e2ee_enabled = on;
            self.request_redraw();
        }
    }

    /// 将当前表单草稿持久化到 `sync-profiles.json`。
    pub(crate) fn sync_form_save(&mut self) {
        let Some(sub) = self.settings.sync_subpage() else {
            return;
        };
        if let Some(reason) = &sub.cloud_blocked_reason {
            self.notify(NoticeKind::Warning, reason.clone());
            return;
        }
        let Some(root) = sub.workspace_root.as_deref() else {
            return;
        };
        let mut profile = sub.draft.clone();
        profile.folder = root.to_path_buf();
        let (root, credentials) = (root.to_path_buf(), sub.credentials.clone());
        let cloud = sub.entry == Setting::CloudServer;
        if cloud {
            let Some(url) = vault_url(&profile.remote_url).filter(|_| {
                credentials
                    .token
                    .as_deref()
                    .is_some_and(|t| !t.trim().is_empty())
            }) else {
                self.notify(NoticeKind::Warning, t!("cloud-invalid").to_owned());
                return;
            };
            if self
                .sync_profiles
                .for_folder(&root)
                .is_some_and(|old| old.remote_url != url)
                && load_credentials(&root).token == credentials.token
            {
                self.notify(NoticeKind::Warning, t!("cloud-change-key").to_owned());
                return;
            }
            if let Err(error) = plinth_backend::fs::create_dir_all(&root) {
                self.notify(NoticeKind::Error, error.to_string());
                return;
            }
            profile.channel = SyncChannelKind::WebDav;
            profile.enabled = true;
            profile.remote_url = url;
            profile.prefix_or_branch.clear();
        }
        if !self.persist_credentials(&root, credentials) {
            return;
        }
        let previous = self.sync_profiles.clone();
        self.sync_profiles.upsert(profile);
        if !self.persist_sync_profiles() {
            self.sync_profiles = previous;
            return;
        }
        if cloud {
            self.close_settings();
            if self.editor.root() == Some(root.as_path()) {
                #[cfg(not(target_arch = "wasm32"))]
                self.sync_active_workspace();
            } else if !self.focus_window_with(&root) {
                self.new_window(Some(root));
            }
            return;
        }
        self.flash_done(t!("settings-sync-form-saved"));
        self.request_redraw();
    }

    /// 移除当前工作区的远端同步绑定并保存。
    pub(crate) fn sync_form_remove(&mut self) {
        let Some(root) = self
            .settings
            .sync_subpage()
            .and_then(|sub| sub.workspace_root.clone())
        else {
            return;
        };
        let previous = self.sync_profiles.clone();
        if self.sync_profiles.remove(&root) {
            if !self.persist_sync_profiles() {
                self.sync_profiles = previous;
                return;
            }
            if self.detail_subpage_setting() == Some(Setting::CloudServer) {
                #[cfg(not(test))]
                {
                    let mut store = CredentialStore::load();
                    if store.remove(&root)
                        && let Err(error) = store.save()
                    {
                        self.notify(NoticeKind::Error, error.to_string());
                        return;
                    }
                }
            }
            if let Some(sub) = self.settings.sync_subpage_mut() {
                sub.credentials = SyncCredentials::default();
                sub.draft = default_draft(Some(&root));
            }
            self.flash_done(t!("settings-sync-form-removed"));
            self.request_redraw();
        }
    }

    fn persist_sync_profiles(&mut self) -> bool {
        #[cfg(all(not(target_arch = "wasm32"), not(test)))]
        let Some(path) = plinth_config::sync::sync_profiles_path() else {
            self.notify(
                NoticeKind::Error,
                t!("sync-profiles-unavailable").to_owned(),
            );
            return false;
        };
        #[cfg(all(not(target_arch = "wasm32"), not(test)))]
        if let Err(error) = self.sync_profiles.save_to(&path) {
            self.notify(
                NoticeKind::Error,
                t!("sync-failed", error = error.to_string()),
            );
            return false;
        }
        true
    }

    /// 凭据有变化时写入凭据文件。
    fn persist_credentials(&mut self, root: &Path, credentials: SyncCredentials) -> bool {
        #[cfg(all(not(target_arch = "wasm32"), not(test)))]
        {
            let mut store = CredentialStore::load();
            if store.get(root).cloned().unwrap_or_default() == credentials {
                return true;
            }
            store.set(root, credentials);
            if let Err(error) = store.save() {
                self.notify(
                    NoticeKind::Error,
                    t!("sync-failed", error = error.to_string()),
                );
                return false;
            }
        }
        #[cfg(any(target_arch = "wasm32", test))]
        let _ = (root, credentials);
        true
    }

    /// 返回「同步通道配置」二级页文本框的当前存储值和占位符。
    pub(super) fn sync_subpage_field_display(
        &self,
        setting: Setting,
    ) -> (Option<String>, &'static str) {
        let non_empty = |value: &str| {
            let trimmed = value.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_owned())
        };
        match setting {
            Setting::SyncFormRemoteUrl => (
                self.settings
                    .sync_subpage()
                    .and_then(|sub| non_empty(&sub.draft.remote_url)),
                if self.detail_subpage_setting() == Some(Setting::CloudServer) {
                    "notes.example.org"
                } else {
                    t!("settings-sync-form-remote-url-placeholder")
                },
            ),
            Setting::SyncFormBucketOrRepo => (
                self.settings
                    .sync_subpage()
                    .and_then(|sub| non_empty(&sub.draft.bucket_or_repo)),
                t!("settings-sync-form-bucket-placeholder"),
            ),
            Setting::SyncFormPrefixOrBranch => (
                self.settings
                    .sync_subpage()
                    .and_then(|sub| non_empty(&sub.draft.prefix_or_branch)),
                t!("settings-sync-form-prefix-placeholder"),
            ),
            Setting::SyncFormRegion => (
                self.settings
                    .sync_subpage()
                    .and_then(|sub| non_empty(&sub.draft.region)),
                t!("settings-sync-form-region-placeholder"),
            ),
            // Keep the saved token masked even outside the editor.
            Setting::SyncFormToken => (
                self.settings
                    .sync_subpage()
                    .and_then(|sub| sub.credentials.token.as_ref())
                    .map(|_| "•".repeat(12)),
                "",
            ),
            _ => (None, ""),
        }
    }

    /// 开始编辑「同步通道配置」二级页文本框时读取初始文本。
    pub(super) fn sync_subpage_field_raw(&self, setting: Setting) -> Option<String> {
        let sub = self.settings.sync_subpage()?;
        match setting {
            Setting::SyncFormRemoteUrl => Some(sub.draft.remote_url.clone()),
            Setting::SyncFormBucketOrRepo => Some(sub.draft.bucket_or_repo.clone()),
            Setting::SyncFormPrefixOrBranch => Some(sub.draft.prefix_or_branch.clone()),
            Setting::SyncFormRegion => Some(sub.draft.region.clone()),
            Setting::SyncFormToken => sub.credentials.token.clone(),
            _ => None,
        }
    }

    /// 提交「同步通道配置」二级页文本框中的新值并退出编辑态。
    pub(super) fn commit_sync_subpage_field(
        &mut self,
        setting: Setting,
        value: Option<String>,
    ) -> bool {
        match setting {
            Setting::SyncFormRemoteUrl
            | Setting::SyncFormBucketOrRepo
            | Setting::SyncFormPrefixOrBranch
            | Setting::SyncFormRegion
            | Setting::SyncFormToken => {
                if let Some(sub) = self.settings.sync_subpage_mut() {
                    let text = value.unwrap_or_default();
                    match setting {
                        Setting::SyncFormRemoteUrl => sub.draft.remote_url = text,
                        Setting::SyncFormBucketOrRepo => sub.draft.bucket_or_repo = text,
                        Setting::SyncFormPrefixOrBranch => sub.draft.prefix_or_branch = text,
                        Setting::SyncFormRegion => sub.draft.region = text,
                        Setting::SyncFormToken => {
                            let text = text.trim();
                            sub.credentials.token = (!text.is_empty()).then(|| text.to_owned());
                        }
                        _ => {}
                    }
                }
                self.finish_setting_edit();
                true
            }
            _ => false,
        }
    }
}

#[test]
fn server_addresses_match_mobile_vault_paths() {
    assert_eq!(
        vault_url(" https://notes.example.org/ ").as_deref(),
        Some("https://notes.example.org/v1/vaults/default")
    );
    assert_eq!(
        vault_url("notes.example.org:8443/custom/").as_deref(),
        Some("https://notes.example.org:8443/custom")
    );
    for invalid in [
        "",
        "http://notes.example.org",
        "bad host",
        "https://",
        "https://user@example.org",
    ] {
        assert!(vault_url(invalid).is_none());
    }
}
