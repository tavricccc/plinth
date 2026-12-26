//! Shared first-run examples. Only the private sync state stores their original hashes.
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::time::{Duration, SystemTime};

use super::{ManifestEntry, WorkspaceManifest, e2ee::sha256_hex};
use dayleaf_markdown::daily::{DateKey, DayPart, day_path};
use dayleaf_markdown::todos::TODO_INBOX;

/// Relative path pinned on a new installation.
pub const PIN: &str = "讀書計畫.md";

/// Seed an empty offline vault once. The state folder is shared by the vault's sync baselines.
///
/// # Errors
/// Returns filesystem errors without overwriting any existing note.
pub fn install(root: &Path, state: &Path, today: DateKey) -> io::Result<bool> {
    let marker = state.join("starter.json");
    if marker.try_exists()? || fs::read_dir(root)?.next().transpose()?.is_some() {
        return Ok(false);
    }
    let mut tasks = include_str!("starter/tasks.md").to_owned();
    for offset in [-2, -1, 0, 1, 3, 40] {
        tasks = tasks.replace(
            &format!("{{{offset}}}"),
            &format!("@{}", today.add_days(offset).stamp()),
        );
    }
    let mut notes = vec![
        (
            "格式總覽.md".to_owned(),
            0,
            include_bytes!("starter/格式總覽.md").as_slice(),
        ),
        (
            PIN.to_owned(),
            3,
            include_bytes!("starter/讀書計畫.md").as_slice(),
        ),
        (
            "小說/第三章 雨夜.md".to_owned(),
            1,
            include_bytes!("starter/第三章 雨夜.md").as_slice(),
        ),
        (
            "小說/角色設定.md".to_owned(),
            12,
            include_bytes!("starter/角色設定.md").as_slice(),
        ),
        (
            "會議記錄.md".to_owned(),
            5,
            include_bytes!("starter/會議記錄.md").as_slice(),
        ),
        (
            "assets/night.png".to_owned(),
            0,
            include_bytes!("starter/night.png").as_slice(),
        ),
        (TODO_INBOX.to_owned(), 0, tasks.as_bytes()),
        (
            day_path(today, DayPart::Thoughts),
            0,
            include_bytes!("starter/thoughts.md").as_slice(),
        ),
    ];
    for (age, body) in [
        (0, include_str!("starter/today.md")),
        (1, "整天在家，晚上煮了番茄麵。\n"),
        (3, "放學後去書店，買了一本講字體的書。\n"),
        (4, "早上把簡報的順序重排，比較像在講故事。\n"),
        (48, "今天在河邊走了很久，風很大。\n"),
    ] {
        notes.push((
            day_path(today.add_days(-age), DayPart::Diary),
            age as u64,
            body.as_bytes(),
        ));
    }
    let now = SystemTime::now();
    let mut originals = WorkspaceManifest::default();
    for (name, _, bytes) in &notes {
        originals.files.insert(
            name.clone(),
            ManifestEntry {
                blob_hash: sha256_hex(bytes),
                size: bytes.len() as u64,
                modified_unix: 0,
            },
        );
    }
    // Record the hashes first so an interrupted install cannot upload half a demo.
    fs::create_dir_all(state)?;
    File::create_new(marker)?.write_all(&originals.to_json_bytes())?;
    for (name, age, bytes) in notes {
        let path = root.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file = File::create_new(path)?;
        file.write_all(bytes)?;
        file.set_modified(now - Duration::from_secs(age * 86_400))?;
    }
    Ok(true)
}
