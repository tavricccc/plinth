//! 编辑器与差异视图共用的字词匹配。

/// 是否为组成词的字符：字母、数字或下划线。
pub(crate) fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// 返回行内的字面匹配，范围以字符列计。
pub(super) fn line_occurrences<'a>(
    chars: &'a [char],
    needle: &'a [char],
    whole_word: bool,
) -> impl Iterator<Item = (usize, usize)> + 'a {
    let n = needle.len();
    let mut at = 0;
    std::iter::from_fn(move || {
        while at + n <= chars.len() {
            let start = at;
            at += 1;
            if chars[start..start + n] != *needle {
                continue;
            }
            if whole_word {
                let before = start.checked_sub(1).map(|i| chars[i]);
                let after = chars.get(start + n).copied();
                if before.is_some_and(is_word_char) || after.is_some_and(is_word_char) {
                    continue;
                }
            }
            at = start + n;
            return Some((start, start + n));
        }
        None
    })
}
