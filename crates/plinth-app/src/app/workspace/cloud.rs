//! iCloud status for the visible file tree. File metadata is read on a worker.

use std::collections::HashMap;
use std::time::Instant;

use plinth_i18n::t;

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CloudStatus {
    OnlineOnly,
    Downloading,
    Uploading,
    Failed,
}

impl CloudStatus {
    pub(crate) fn transferring(self) -> bool {
        matches!(self, Self::Downloading | Self::Uploading)
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::OnlineOnly => t!("workspace-icloud-online-only"),
            Self::Downloading => t!("workspace-icloud-downloading"),
            Self::Uploading => t!("workspace-icloud-uploading"),
            Self::Failed => t!("workspace-icloud-error"),
        }
    }
}

#[derive(Default)]
pub(crate) struct CloudRows {
    statuses: HashMap<PathBuf, CloudStatus>,
}

impl App {
    pub(crate) fn cloud_status(&self, path: &Path) -> Option<CloudStatus> {
        let status = *self.panels.tree.cloud.statuses.get(path)?;
        if status == CloudStatus::OnlineOnly
            && self
                .editor
                .active()
                .is_some_and(|doc| doc.path.as_deref() == Some(path) && doc.is_pending())
        {
            return Some(CloudStatus::Downloading);
        }
        Some(status)
    }
}

impl App {
    pub(in crate::app) fn cloud_rows_tick(&mut self, _: Instant) -> Option<Instant> {
        None
    }
}
