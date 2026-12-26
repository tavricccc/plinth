//! 「同步 › 同步通道配置」二级页面状态、互斥校验与表单写回逻辑。

use std::path::{Path, PathBuf};

#[cfg(not(test))]
use dayleaf_config::sync::CredentialStore;
use dayleaf_config::sync::{FolderSyncProfile, SyncChannelKind, SyncCredentials};
use dayleaf_i18n::t;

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
    /// 临时密码输入，仅用于登录换取设备会话令牌，不落盘。
    pub password: String,
}

fn default_draft(root: Option<&Path>) -> FolderSyncProfile {
    FolderSyncProfile {
        folder: root.map_or_else(PathBuf::new, Path::to_path_buf),
        channel: SyncChannelKind::WebDav,
        enabled: false,
        remote_url: String::new(),
        bucket_or_repo: String::new(),
        prefix_or_branch: String::new(),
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

fn server_origin(remote_url: &str) -> Option<String> {
    let rest = remote_url.strip_prefix("https://")?;
    let host = rest.split('/').next()?;
    (!host.is_empty()).then(|| format!("https://{host}"))
}

#[cfg(not(test))]
enum LoginError {
    InvalidCredentials,
    SetupRequired,
    Other(String),
}

#[cfg(not(test))]
fn device_label() -> String {
    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_default();
    let host = host.trim();
    if host.is_empty() {
        format!("Dayleaf ({})", std::env::consts::OS)
    } else {
        format!("{host} ({})", std::env::consts::OS)
    }
}

#[cfg(not(test))]
fn login_device(remote_url: &str, username: &str, password: &str) -> Result<String, LoginError> {
    let origin = server_origin(remote_url)
        .ok_or_else(|| LoginError::Other("Invalid server URL.".to_owned()))?;
    let url = format!("{origin}/v1/auth/login");
    let body = serde_json::json!({
        "username": username,
        "password": password,
        "device": device_label(),
    })
    .to_string();
    let headers = vec![("Content-Type".to_owned(), "application/json".to_owned())];
    let resp = crate::app::sync::curl::http_request("POST", &url, &headers, Some(body.as_bytes()))
        .map_err(LoginError::Other)?;
    match resp.status {
        200 => {
            let value: serde_json::Value = serde_json::from_slice(&resp.body)
                .map_err(|_| LoginError::Other("Invalid login response.".to_owned()))?;
            let token = value
                .get("token")
                .and_then(serde_json::Value::as_str)
                .filter(|t| !t.is_empty())
                .map(str::to_owned)
                .ok_or_else(|| LoginError::Other("Invalid login response.".to_owned()))?;
            Ok(token)
        }
        401 | 403 => Err(LoginError::InvalidCredentials),
        409 => Err(LoginError::SetupRequired),
        code => Err(LoginError::Other(format!("HTTP {code}"))),
    }
}

#[cfg(not(test))]
fn logout_device(remote_url: &str, token: &str) {
    let Some(origin) = server_origin(remote_url) else {
        return;
    };
    let url = format!("{origin}/v1/auth/logout");
    let headers = vec![("Authorization".to_owned(), format!("Bearer {token}"))];
    let _ = crate::app::sync::curl::http_request("POST", &url, &headers, None);
}

impl App {
    pub(crate) fn configured_cloud(&self) -> Option<PathBuf> {
        let root = crate::cloud_root()?;
        self.sync_profiles
            .for_folder(&root)
            .is_some_and(crate::is_cloud_profile)
            .then_some(root)
    }

    pub(crate) fn open_cloud_library(&mut self) {
        if let Some(root) = self.configured_cloud()
            && self.editor.root() != Some(root.as_path())
            && dayleaf_backend::fs::is_dir(&root)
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
        let workspace_root = crate::cloud_root();
        let return_scroll = self.settings.scroll;
        let return_selected = Some(self.settings.selected);
        let cloud_blocked_reason = workspace_root
            .as_deref()
            .and_then(|root| crate::app::sync::validate_sync_binding(root).err());
        let draft = workspace_root
            .as_deref()
            .and_then(|root| {
                self.sync_profiles
                    .for_folder(root)
                    .filter(|p| crate::is_cloud_profile(p))
                    .cloned()
            })
            .unwrap_or_else(|| default_draft(workspace_root.as_deref()));

        let credentials = workspace_root
            .as_deref()
            .filter(|_| draft.enabled)
            .map(load_credentials)
            .unwrap_or_default();

        let subpage = ActiveSubpage::Sync(SyncSubpageState {
            entry: Setting::CloudServer,
            return_scroll,
            return_selected,
            workspace_root,
            cloud_blocked_reason,
            draft,
            credentials,
            password: String::new(),
        });
        self.enter_settings_subpage(subpage, Setting::SyncFormRemoteUrl);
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
            .is_some_and(|root| {
                self.sync_profiles
                    .for_folder(root)
                    .is_some_and(crate::is_cloud_profile)
            })
    }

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
        let (root, mut credentials, password) = (
            root.to_path_buf(),
            sub.credentials.clone(),
            sub.password.clone(),
        );
        let username = credentials
            .username
            .as_deref()
            .map(str::trim)
            .filter(|u| !u.is_empty())
            .map(str::to_owned);
        let Some((url, username)) = vault_url(&profile.remote_url).zip(username) else {
            self.notify(NoticeKind::Warning, t!("cloud-invalid").to_owned());
            return;
        };

        let saved_profile = self.sync_profiles.for_folder(&root).cloned();
        let saved_creds = load_credentials(&root);
        let server_changed = saved_profile
            .as_ref()
            .is_some_and(|old| old.remote_url != url);
        let user_changed = saved_creds.username.as_deref() != Some(username.as_str());
        let needs_login =
            !password.is_empty() || credentials.token.is_none() || server_changed || user_changed;

        if needs_login {
            if password.is_empty() {
                self.notify(NoticeKind::Warning, t!("cloud-invalid").to_owned());
                return;
            }
            #[cfg(not(test))]
            match login_device(&url, &username, &password) {
                Ok(token) => {
                    if let (Some(old_profile), Some(old_token)) =
                        (saved_profile.as_ref(), saved_creds.token.as_deref())
                    {
                        logout_device(&old_profile.remote_url, old_token);
                    }
                    credentials.token = Some(token);
                }
                Err(LoginError::InvalidCredentials) => {
                    self.notify(NoticeKind::Warning, t!("cloud-auth-error").to_owned());
                    return;
                }
                Err(LoginError::SetupRequired) => {
                    self.notify(NoticeKind::Warning, t!("cloud-setup-required").to_owned());
                    return;
                }
                Err(LoginError::Other(error)) => {
                    self.notify(NoticeKind::Error, t!("sync-failed", error = error));
                    return;
                }
            }
            #[cfg(test)]
            {
                credentials.token = Some("test-session-token".to_owned());
            }
        }
        credentials.username = Some(username);
        credentials.password = None;

        if let Err(error) = dayleaf_backend::fs::create_dir_all(&root) {
            self.notify(NoticeKind::Error, error.to_string());
            return;
        }
        profile.channel = SyncChannelKind::WebDav;
        profile.enabled = true;
        if profile.remote_url != url {
            profile.last_synced_unix = None;
        }
        profile.remote_url = url;
        profile.prefix_or_branch.clear();
        if !self.persist_credentials(&root, credentials) {
            return;
        }
        let previous = self.sync_profiles.clone();
        self.sync_profiles.upsert(profile);
        if !self.persist_sync_profiles() {
            self.sync_profiles = previous;
            return;
        }
        self.tasks.auto_sync = Default::default();
        self.close_settings();
        if self.editor.root() == Some(root.as_path()) {
            self.sync_active_workspace();
        } else if !self.focus_window_with(&root) {
            self.new_window(Some(root));
        }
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
        let saved_url = self
            .sync_profiles
            .for_folder(&root)
            .map(|p| p.remote_url.clone());
        if self.sync_profiles.remove(&root) {
            if !self.persist_sync_profiles() {
                self.sync_profiles = previous;
                return;
            }
            if self.detail_subpage_setting() == Some(Setting::CloudServer) {
                #[cfg(not(test))]
                {
                    let mut store = CredentialStore::load();
                    if let (Some(url), Some(token)) = (
                        saved_url.as_deref(),
                        store.get(&root).and_then(|c| c.token.as_deref()),
                    ) {
                        logout_device(url, token);
                    }
                    if store.remove(&root)
                        && let Err(error) = store.save()
                    {
                        self.notify(NoticeKind::Error, error.to_string());
                        return;
                    }
                }
                #[cfg(test)]
                let _ = saved_url;
            }
            if let Some(sub) = self.settings.sync_subpage_mut() {
                sub.credentials = SyncCredentials::default();
                sub.draft = default_draft(Some(&root));
                sub.password.clear();
            }
            self.flash_done(t!("settings-sync-form-removed"));
            self.request_redraw();
        }
    }

    fn persist_sync_profiles(&mut self) -> bool {
        #[cfg(not(test))]
        let Some(path) = dayleaf_config::sync::sync_profiles_path() else {
            self.notify(
                NoticeKind::Error,
                t!("sync-profiles-unavailable").to_owned(),
            );
            return false;
        };
        #[cfg(not(test))]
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
        #[cfg(not(test))]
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
        #[cfg(test)]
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
                "notes.example.org",
            ),
            Setting::SyncFormUsername => (
                self.settings
                    .sync_subpage()
                    .and_then(|sub| sub.credentials.username.as_deref())
                    .and_then(non_empty),
                "",
            ),
            Setting::SyncFormPassword => (
                self.settings
                    .sync_subpage()
                    .filter(|sub| !sub.password.is_empty() || sub.credentials.token.is_some())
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
            Setting::SyncFormUsername => sub.credentials.username.clone(),
            Setting::SyncFormPassword => (!sub.password.is_empty()).then(|| sub.password.clone()),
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
            Setting::SyncFormRemoteUrl | Setting::SyncFormUsername | Setting::SyncFormPassword => {
                if let Some(sub) = self.settings.sync_subpage_mut() {
                    let text = value.unwrap_or_default();
                    match setting {
                        Setting::SyncFormRemoteUrl => sub.draft.remote_url = text,
                        Setting::SyncFormUsername => {
                            let text = text.trim();
                            sub.credentials.username = (!text.is_empty()).then(|| text.to_owned());
                        }
                        Setting::SyncFormPassword => sub.password = text,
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
    assert_eq!(
        server_origin("https://notes.example.org/v1/vaults/default").as_deref(),
        Some("https://notes.example.org")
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
