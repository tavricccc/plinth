//! 跨卷移动：无法直接改名时，先复制，逐字节核对副本，再把原件交给系统回收站。

use super::{Copying, copy_item};
use dayleaf_backend::fs::{self, Kind, Metadata};
use dayleaf_i18n::t;
use std::collections::BTreeMap;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// 一个目录树中每一项的相对路径和文件信息；单个文件的相对路径为空。
type Tree = BTreeMap<PathBuf, Metadata>;

fn changed() -> io::Error {
    io::Error::other(t!("workspace-tree-copy-differs"))
}

impl Copying {
    /// 把 `from` 移动到另一个卷上尚不存在的 `to`，原件由 `trash` 移除。
    ///
    /// 复制先写入目标目录中的临时目录，核对无误、原件在此期间也没有变化时才以最终名字出现。
    /// 核对之后仍可能有别的程序写入原件，因此 `trash` 应把它送进回收站，而不是直接删除。
    ///
    /// # Errors
    ///
    /// 目标已存在、复制取消、内容不一致或原件无法移除时返回错误，原件都保留。最后一种情况下
    /// 副本也保留，错误的文字会说明它的位置。
    pub fn move_across_volumes(
        &self,
        from: &Path,
        to: &Path,
        trash: impl FnOnce(&Path) -> io::Result<()>,
    ) -> io::Result<()> {
        let before = tree(from)?;
        let staging = staging_dir(to)?;
        let staged = staging.join("item");
        let copied = (|| {
            copy_item(from, &staged, |a, b| fs::copy_symlink(a, b), self)?;
            self.verify(from, &before, &staged)?;
            fs::rename_no_replace(&staged, to)
        })();
        let _ = fs::remove_all(&staging);
        copied?;
        trash(from).map_err(|e| {
            io::Error::new(
                e.kind(),
                t!(
                    "workspace-tree-copy-retained",
                    path = to.display().to_string(),
                    error = e.to_string()
                ),
            )
        })
    }

    /// 核对副本 `copy` 与 `from` 完全一致，并且 `from` 与 `before` 相比没有变化。
    fn verify(&self, from: &Path, before: &Tree, copy: &Path) -> io::Result<()> {
        let copied = tree(copy)?;
        // 不同卷上的修改时间和目录大小可以不同，路径、种类和内容须一致。
        if !before.keys().eq(copied.keys()) {
            return Err(changed());
        }
        for (rel, meta) in before {
            if self.is_cancelled() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let (a, b) = (at(from, rel), at(copy, rel));
            let same = copied[rel].kind == meta.kind
                && match meta.kind {
                    Kind::File => same_bytes(&a, &b)?,
                    Kind::Symlink => fs::read_link(&a)? == fs::read_link(&b)?,
                    _ => true,
                };
            if !same {
                return Err(changed());
            }
        }
        if &tree(from)? != before {
            return Err(changed());
        }
        Ok(())
    }
}

/// `root` 中相对路径为 `rel` 的一项；`rel` 为空时是 `root` 本身。
fn at(root: &Path, rel: &Path) -> PathBuf {
    if rel.as_os_str().is_empty() {
        root.to_path_buf()
    } else {
        root.join(rel)
    }
}

fn tree(root: &Path) -> io::Result<Tree> {
    let mut items = Tree::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(rel) = pending.pop() {
        let path = at(root, &rel);
        let meta = fs::symlink_metadata(&path)?;
        match meta.kind {
            Kind::Dir => {
                for entry in fs::read_dir(&path)? {
                    pending.push(rel.join(&entry?.name));
                }
            }
            Kind::File | Kind::Symlink => {}
            Kind::Other => return Err(io::ErrorKind::Unsupported.into()),
        }
        items.insert(rel, meta);
    }
    Ok(items)
}

/// 在 `to` 所在的目录中新建一个临时目录。同步会跳过这种名字（以 `.tmp` 结尾）。
fn staging_dir(to: &Path) -> io::Result<PathBuf> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let parent = to.parent().ok_or(io::ErrorKind::InvalidInput)?;
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = parent.join(format!(".dayleaf-move-{}-{n}.tmp", std::process::id()));
        match fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "跨卷移动只发生在本机，逐块读取以免把大文件整个读进内存"
)]
fn same_bytes(a: &Path, b: &Path) -> io::Result<bool> {
    let open = |path| std::fs::File::open(path).map(io::BufReader::new);
    let (mut a, mut b) = (open(a)?, open(b)?);
    let (mut left, mut right) = (vec![0; 64 * 1024], vec![0; 64 * 1024]);
    loop {
        let n = a.read(&mut left)?;
        if n == 0 {
            return Ok(b.read(&mut right)? == 0);
        }
        match b.read_exact(&mut right[..n]) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(false),
            Err(e) => return Err(e),
        }
        if left[..n] != right[..n] {
            return Ok(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::scratch;

    #[test]
    fn only_identical_copies_of_unchanged_originals_pass() {
        for case in ["same", "source", "added", "target", "missing", "cancel"] {
            let dir = scratch(&format!("move-verify-{case}"));
            let (from, to) = (dir.join("from"), dir.join("to"));
            for root in [&from, &to] {
                std::fs::create_dir_all(root.join("nested")).unwrap();
                std::fs::write(root.join("nested/note"), "old").unwrap();
            }
            let copying = Copying::default();
            let before = tree(&from).unwrap();
            match case {
                "source" => std::fs::write(from.join("nested/note"), "newer").unwrap(),
                "added" => std::fs::write(from.join("nested/new"), "late").unwrap(),
                "target" => std::fs::write(to.join("nested/note"), "bad").unwrap(),
                "missing" => std::fs::remove_file(to.join("nested/note")).unwrap(),
                "cancel" => copying.cancel(),
                _ => {}
            }
            assert_eq!(
                copying.verify(&from, &before, &to).is_ok(),
                case == "same",
                "{case}"
            );
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn the_original_only_goes_after_the_copy_is_in_place() {
        let dir = scratch("move-across");
        let (from, to, trash) = (dir.join("from"), dir.join("to"), dir.join("trash"));
        std::fs::create_dir_all(&from).unwrap();
        std::fs::write(from.join("note"), "ok").unwrap();
        let copying = Copying::default();

        // 目标已存在：两边都不动，也不留下临时目录。
        std::fs::write(&to, "late").unwrap();
        copying
            .move_across_volumes(&from, &to, |_| panic!("must keep the original"))
            .unwrap_err();
        assert_eq!(std::fs::read(&to).unwrap(), b"late");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_file(&to).unwrap();

        // 原件移不走：两份都保留。
        let error = copying
            .move_across_volumes(&from, &to, |_| Err(io::ErrorKind::PermissionDenied.into()))
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert!(from.join("note").exists() && to.join("note").exists());
        std::fs::remove_dir_all(&to).unwrap();

        copying
            .move_across_volumes(&from, &to, |path| std::fs::rename(path, &trash))
            .unwrap();
        assert!(!from.exists() && trash.exists());
        assert_eq!(std::fs::read(to.join("note")).unwrap(), b"ok");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
