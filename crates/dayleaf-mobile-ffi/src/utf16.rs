//! UTF-8 byte offsets to UTF-16 code unit offsets, for `UIKit` `NSRange` interop.

/// Converts between UTF-8 byte offsets and UTF-16 code unit offsets of one string.
///
/// Built in a single pass; offsets inside a character round down to its start.
pub struct Utf16Index {
    /// Entry `i` holds the UTF-16 offset of byte `i`; the last entry is the full length.
    map: Vec<u32>,
}

impl Utf16Index {
    /// Builds the table for `text`.
    pub fn new(text: &str) -> Self {
        let mut map = Vec::with_capacity(text.len() + 1);
        let mut at = 0u32;
        for ch in text.chars() {
            map.resize(map.len() + ch.len_utf8(), at);
            at += ch.len_utf16() as u32;
        }
        map.push(at);
        Self { map }
    }

    /// UTF-16 offset of `byte`, clamped to the end of the text.
    pub fn utf16(&self, byte: usize) -> usize {
        self.map[byte.min(self.map.len() - 1)] as usize
    }

    /// Byte offset of `utf16`, clamped to the end of the text.
    pub fn byte(&self, utf16: usize) -> usize {
        self.map
            .partition_point(|&at| (at as usize) < utf16)
            .min(self.map.len() - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_cjk_and_surrogate_pairs_both_ways() {
        let text = "A繁🐈!";
        let index = Utf16Index::new(text);
        for (byte, utf16) in [(0, 0), (1, 1), (4, 2), (8, 4), (9, 5)] {
            assert_eq!(index.utf16(byte), utf16);
            assert_eq!(index.byte(utf16), byte);
        }
        assert_eq!(index.utf16(99), 5);
        assert_eq!(index.byte(99), text.len());
        assert_eq!(Utf16Index::new("").byte(3), 0);
    }
}
