//! 同步通道配置、凭据隔离存储、客户端端到端加密（E2EE）与统一内容寻址同步引擎。
//!
//! 本模块不直接发起网络系统调用，保持 `wasm32` 与离线测试环境完全可编译；具体传输由
//! `plinth-app` 提供 `RemoteStore` 适配器完成。

pub mod cloud;
pub mod credentials;
pub mod e2ee;
pub mod engine;
pub mod profiles;
#[cfg(not(target_arch = "wasm32"))]
pub mod starter;
pub mod trash;
pub mod versions;

#[cfg(test)]
mod tests;

pub use credentials::{CredentialStore, SyncCredentials, credentials_path};
pub use engine::{
    LOCAL_CHANGED, LocalDirStore, ManifestEntry, MemoryStore, RemoteStore, SyncOptions,
    SyncSummary, TOO_LARGE, WorkspaceManifest, sync_with_baseline, sync_workspace,
};
pub use profiles::{FolderSyncProfile, SyncChannelKind, SyncProfiles, sync_profiles_path};
