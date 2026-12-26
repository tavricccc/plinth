//! 列表键盘步进（单步、翻页、禁用项跳过、闭环/钳位）与连续键入跳转（Typeahead）原语。

/// 按步长 `delta` 在长度为 `len` 的列表中移动高亮索引，自动跳过所有 `is_disabled` 项。
///
/// - `loop_focus == true` 时越过首尾自动绕回（用于菜单、补全列表、对话框 Tab 环）；
/// - `loop_focus == false` 时在首尾可用项处停止（用于文件搜索列表、翻页跳转）；
/// - 若列表为空或全部条目均被禁用，返回 `None`。
pub fn step_index(
    current: Option<usize>,
    delta: isize,
    len: usize,
    loop_focus: bool,
    is_disabled: impl Fn(usize) -> bool,
) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let first_enabled = (0..len).find(|&i| !is_disabled(i))?;
    let last_enabled = (0..len).rfind(|&i| !is_disabled(i))?;

    if delta == 0 {
        return match current {
            Some(i) if i < len && !is_disabled(i) => Some(i),
            _ => Some(first_enabled),
        };
    }

    let forward = delta > 0;
    let abs = delta.unsigned_abs();

    if loop_focus {
        if abs == 1 {
            let start = match current {
                Some(c) if c < len => {
                    if forward {
                        (c + 1) % len
                    } else {
                        (c + len - 1) % len
                    }
                }
                _ if forward => 0,
                _ => len - 1,
            };
            return (0..len)
                .map(|k| {
                    if forward {
                        (start + k) % len
                    } else {
                        (start + len - (k % len)) % len
                    }
                })
                .find(|&i| !is_disabled(i));
        }
        let base = current.filter(|&c| c < len).unwrap_or(0) as isize;
        let target = (base + delta).rem_euclid(len as isize) as usize;
        return (0..len)
            .map(|k| {
                if forward {
                    (target + k) % len
                } else {
                    (target + len - (k % len)) % len
                }
            })
            .find(|&i| !is_disabled(i));
    }

    if abs == 1 {
        let Some(c) = current.filter(|&c| c < len) else {
            return Some(if forward { first_enabled } else { last_enabled });
        };
        let found = if forward {
            ((c + 1)..len).find(|&i| !is_disabled(i))
        } else {
            (0..c).rev().find(|&i| !is_disabled(i))
        };
        return found.or_else(|| {
            if !is_disabled(c) {
                Some(c)
            } else {
                Some(if forward { last_enabled } else { first_enabled })
            }
        });
    }

    let base = current.filter(|&c| c < len).unwrap_or(0);
    if forward {
        let target = base.saturating_add(abs).min(len - 1);
        (0..=target)
            .rev()
            .find(|&i| !is_disabled(i))
            .or(Some(first_enabled))
    } else {
        let target = base.saturating_sub(abs);
        (target..len)
            .find(|&i| !is_disabled(i))
            .or(Some(last_enabled))
    }
}

/// 按当前键入文本 `query` 从列表中查找下一个匹配项并跳过禁用条目。
///
/// - 当 `query` 为单个字符时，从当前索引的下一位开始绕回查找，实现连按同一字母循环切换；
/// - 当 `query` 为多字符前缀时，从当前索引开始绕回查找，使当前已高亮且仍匹配扩展前缀的行保持不变。
pub fn find_typeahead_match(
    current: Option<usize>,
    query: &str,
    len: usize,
    matches: impl Fn(usize, &str) -> bool,
    is_disabled: impl Fn(usize) -> bool,
) -> Option<usize> {
    if len == 0 || query.is_empty() {
        return None;
    }
    let start = match current {
        Some(c) if c < len && query.chars().count() == 1 => (c + 1) % len,
        Some(c) if c < len => c,
        _ => 0,
    };
    (0..len)
        .map(|offset| (start + offset) % len)
        .find(|&i| !is_disabled(i) && matches(i, query))
}
