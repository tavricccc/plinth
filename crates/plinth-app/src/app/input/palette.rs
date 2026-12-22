/// 将查询串规范化为字符序列：转为小写，并去掉空白字符。
pub(in crate::app) fn needle(query: &str) -> Vec<char> {
    query
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

/// 返回 `needle` 与 `text` 的匹配得分，得分越小匹配度越高；不匹配时返回 `None`。
///
/// 得分规则：连续出现时为首个匹配在 `text`（去空白、转小写后）中的字符偏移；
/// 仅按顺序分散出现时为 1000 加上首个字符的偏移，因此总是排在连续匹配之后。
///
/// # Panics
///
/// `needle` 为空时 panic（`windows(0)` 不合法），调用方需要先排除空查询。
pub(in crate::app) fn rate(needle: &[char], text: &str) -> Option<u32> {
    let hay: Vec<char> = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect();
    if let Some(at) = hay.windows(needle.len()).position(|w| w == needle) {
        return Some(at as u32);
    }
    // 分散出现：needle 的字符按顺序都能找到，得分加 1000，排在连续匹配之后。
    let mut rest = hay.iter();
    let mut first = None;
    for c in needle {
        let at = rest.position(|h| h == c)?;
        first.get_or_insert(at);
    }
    Some(1000 + first.unwrap_or(0) as u32)
}

/// 返回 `needle` 在 `text` 里命中的字符下标，面板据此把这些字符标出来。
///
/// 下标按 `text` 原文计算，升序排列。规则与 [`rate`] 相同：连续出现时是第一处那一段，否则
/// 是按顺序最先找到的几处；不命中时为空。
pub(in crate::app) fn matched(needle: &[char], text: &str) -> Vec<usize> {
    // 去空白、转小写后的每个字符，连同它在原文里是第几个字符。
    let hay: Vec<(char, usize)> = text
        .chars()
        .enumerate()
        .filter(|(_, c)| !c.is_whitespace())
        .flat_map(|(i, c)| c.to_lowercase().map(move |l| (l, i)))
        .collect();
    if needle.is_empty() || needle.len() > hay.len() {
        return Vec::new();
    }
    let same = |w: &[(char, usize)]| w.iter().map(|h| h.0).eq(needle.iter().copied());
    let mut out: Vec<usize> = match hay.windows(needle.len()).position(same) {
        Some(at) => hay[at..at + needle.len()].iter().map(|h| h.1).collect(),
        None => {
            let mut rest = hay.iter();
            let found: Option<Vec<usize>> = needle
                .iter()
                .map(|c| rest.find(|h| h.0 == *c).map(|h| h.1))
                .collect();
            found.unwrap_or_default()
        }
    };
    out.dedup();
    out
}
