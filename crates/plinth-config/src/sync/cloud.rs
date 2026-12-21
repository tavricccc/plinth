//! Conditional reads shared by the personal cloud clients.

use std::sync::{Arc, Mutex};

use super::engine::RemoteObject;

/// Avoid an existence check for small idempotent uploads.
pub const DIRECT_UPLOAD_LIMIT: u64 = 64 * 1024;

/// Largest file the sync worker accepts, `R2_LIMIT` in `store.mjs`.
pub const UPLOAD_LIMIT: u64 = 50_000_000;

struct Snapshot {
    vault: String,
    tag: String,
    body: Vec<u8>,
}

// Keep only the last manifest, never credentials or attachment data.
static LAST: Mutex<Option<Arc<Snapshot>>> = Mutex::new(None);

type Response = (u16, Vec<u8>, Option<String>);

/// Revalidate every read, even on a cache hit. Keep the exact snapshot alive
/// across the request so another window can refresh the cache concurrently.
///
/// # Errors
/// Returns transport errors and rejects unexpected HTTP responses.
pub fn get(
    vault: &str,
    key: &str,
    send: impl FnOnce(Option<&str>) -> Result<Response, String>,
) -> Result<Option<RemoteObject>, String> {
    let manifest = key == "manifest.json";
    let cached = if manifest {
        LAST.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .filter(|s| s.vault == vault)
            .cloned()
    } else {
        None
    };
    let (status, body, tag) = send(cached.as_ref().map(|s| s.tag.as_str()))?;
    match status {
        200 => {
            if manifest
                && let Some(value) = &tag
                && value.parse::<u64>().is_ok()
                && body.len() <= 8 * 1024 * 1024
            {
                *LAST
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) =
                    Some(Arc::new(Snapshot {
                        vault: vault.to_owned(),
                        tag: value.clone(),
                        body: body.clone(),
                    }));
            }
            Ok(Some((body, tag)))
        }
        304 => {
            let snapshot = cached
                .filter(|s| tag.as_ref() == Some(&s.tag))
                .ok_or_else(|| "Unexpected manifest validator".to_owned())?;
            Ok(Some((snapshot.body.clone(), tag)))
        }
        404 => Ok(None),
        code => Err(format!("Cloud GET {key} returned HTTP {code}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conditional_reads_are_scoped_and_never_mask_failures() {
        let key = "manifest.json";
        let first = get("a", key, |_| Ok((200, vec![1], Some("3".into())))).unwrap();
        let cached = get("a", key, |tag| {
            assert_eq!(tag, Some("3"));
            Ok((304, vec![], Some("3".into())))
        })
        .unwrap();
        assert_eq!(first, cached);
        for (vault, path) in [("b", key), ("a", "objects/a.bin")] {
            assert!(
                get(vault, path, |tag| {
                    assert!(tag.is_none());
                    Ok((304, vec![], Some("3".into())))
                })
                .is_err()
            );
        }
        assert!(get("a", key, |_| Ok((401, vec![], None))).is_err());
    }
}
