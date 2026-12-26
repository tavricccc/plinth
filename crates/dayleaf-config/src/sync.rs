//! 同步通道配置、凭据隔离存储、客户端端到端加密（E2EE）与统一内容寻址同步引擎。
//!
//! 本模块不直接发起网络系统调用，可以离线测试；具体传输由 `dayleaf-app` 和 iOS 应用
//! 各自完成。

pub mod cloud;
pub mod credentials;
pub mod e2ee;
pub mod engine;
pub mod pictures;
pub mod profiles;
mod round;
mod scan;
pub mod starter;
pub mod trash;
pub mod versions;

#[cfg(test)]
mod tests;

pub use credentials::{CredentialStore, SyncCredentials, credentials_path};
pub use engine::{
    LocalDirStore, ManifestEntry, MemoryStore, RemoteStore, SyncOptions, SyncSummary, TOO_LARGE,
    WorkspaceManifest, baseline_path, is_busy, sync_with_retries, sync_workspace,
};
pub use profiles::{FolderSyncProfile, SyncChannelKind, SyncProfiles, sync_profiles_path};
