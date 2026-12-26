//! SHA-256 content hashing for disk conflict detection.

use std::io::{self, Read};
use std::path::Path;

use ropey::Rope;
use sha2::{Digest as _, Sha256};

use super::UTF8_BOM;

/// The digest as lowercase hex.
pub(crate) fn hex(hasher: Sha256) -> String {
    format!("{:x}", hasher.finalize())
}

pub(crate) fn is_valid_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(crate) fn hash_bytes(bytes: &[u8]) -> String {
    hex(Sha256::new_with_prefix(bytes))
}

pub(crate) fn hash_rope(rope: &Rope, bom: bool) -> String {
    let mut hasher = Sha256::new();
    if bom {
        hasher.update(UTF8_BOM);
    }
    for chunk in rope.chunks() {
        hasher.update(chunk.as_bytes());
    }
    hex(hasher)
}

pub(crate) fn hash_file(path: &Path) -> io::Result<String> {
    let mut opened = dayleaf_backend::fs::open(path, 0)?;
    let mut reader = opened.reader()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 << 10];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(hasher))
}

/// Reader wrapper that hashes every byte read into a shared [`Sha256`].
pub(crate) struct HashingReader<'a, R> {
    inner: R,
    hasher: &'a mut Sha256,
}

impl<'a, R> HashingReader<'a, R> {
    pub(crate) fn new(inner: R, hasher: &'a mut Sha256) -> Self {
        Self { inner, hasher }
    }
}

impl<R: Read> Read for HashingReader<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.hasher.update(&buf[..n]);
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_nist_vectors() {
        assert_eq!(
            hash_bytes(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hash_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hash_bytes(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }
}
