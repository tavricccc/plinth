//! Shared daily note (`日記/YYYY-MM-DD.md`), quick-thought (`日記/隨手記/YYYY-MM-DD.md`),
//! and calendar date rules matching `ios/Dayleaf/Core/Day.swift` and `Thought.swift`.

use std::collections::HashMap;
use std::ops::Range;

use crate::web_link;

/// Part of a calendar day; each part lives in its own Markdown file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DayPart {
    /// `日記/YYYY-MM-DD.md`
    Diary,
    /// `日記/隨手記/YYYY-MM-DD.md`
    Thoughts,
}

impl DayPart {
    /// Fixed folder name relative to the notebook root (never localized).
    pub const fn folder(self) -> &'static str {
        match self {
            Self::Diary => "日記",
            Self::Thoughts => "日記/隨手記",
        }
    }

    /// Traditional Chinese (Taiwan) UI label.
    pub const fn title_zh_tw(self) -> &'static str {
        match self {
            Self::Diary => "日記",
            Self::Thoughts => "隨手記",
        }
    }
}

/// Pure local-calendar date `(year, month 1..=12, day 1..=31)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateKey {
    /// Proleptic Gregorian year (e.g. `2026`).
    pub year: i32,
    /// Month `1..=12`.
    pub month: u32,
    /// Day of month `1..=31`.
    pub day: u32,
}

impl DateKey {
    /// Construct a validated calendar date; returns `None` for invalid dates such as `2026-02-30`.
    pub const fn new(year: i32, month: u32, day: u32) -> Option<Self> {
        if month < 1 || month > 12 || day < 1 || day > days_in_month(year, month) {
            return None;
        }
        Some(Self { year, month, day })
    }

    /// Parse `YYYY-MM-DD`.
    pub fn parse(stamp: &str) -> Option<Self> {
        let bytes = stamp.as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return None;
        }
        let year = stamp[0..4].parse::<i32>().ok()?;
        let month = stamp[5..7].parse::<u32>().ok()?;
        let day = stamp[8..10].parse::<u32>().ok()?;
        Self::new(year, month, day)
    }

    /// Format as `YYYY-MM-DD`.
    pub fn stamp(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Convert to civil days since 1970-01-01 (Howard Hinnant's algorithm).
    pub const fn to_days(self) -> i64 {
        let y = self.year as i64 - if self.month <= 2 { 1 } else { 0 };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = (y - era * 400) as u64;
        let m = self.month as u64;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + self.day as u64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe as i64 - 719_468
    }

    /// Convert from civil days since 1970-01-01.
    pub const fn from_days(z: i64) -> Self {
        let z = z + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
        let y = yoe as i64 + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
        Self {
            year,
            month: m as u32,
            day: d as u32,
        }
    }

    /// Signed difference in whole calendar days: `end - self`.
    pub const fn days_until(self, end: Self) -> i64 {
        end.to_days() - self.to_days()
    }

    /// Add `delta` calendar days.
    pub const fn add_days(self, delta: i64) -> Self {
        Self::from_days(self.to_days() + delta)
    }

    /// Day of week where `0 = Sunday .. 6 = Saturday`.
    pub const fn weekday_sun0(self) -> u32 {
        // 1970-01-01 was a Thursday (4).
        (self.to_days() + 4).rem_euclid(7) as u32
    }

    /// Traditional Chinese weekday string (`星期日`..`星期六`).
    pub const fn weekday_zh_tw(self) -> &'static str {
        match self.weekday_sun0() {
            0 => "星期日",
            1 => "星期一",
            2 => "星期二",
            3 => "星期三",
            4 => "星期四",
            5 => "星期五",
            _ => "星期六",
        }
    }

    /// Single-character weekday label (`日`..`六`).
    pub const fn weekday_short_zh_tw(self) -> &'static str {
        match self.weekday_sun0() {
            0 => "日",
            1 => "一",
            2 => "二",
            3 => "三",
            4 => "四",
            5 => "五",
            _ => "六",
        }
    }

    /// The Monday strictly after `self` (matches iOS `Day.nextMonday(after:)`).
    pub const fn next_monday(self) -> Self {
        // Swift Calendar weekday: Sunday = 1 .. Saturday = 7.
        let swift_weekday = self.weekday_sun0() as i64 + 1;
        let delta = (8 - swift_weekday) % 7 + 1;
        self.add_days(delta)
    }

    /// The 7 dates of the week containing `self` (shifted by `offset` weeks), starting Sunday.
    pub fn week(self, offset_weeks: i64) -> [Self; 7] {
        let sunday = self.add_days(-(self.weekday_sun0() as i64) + offset_weeks * 7);
        [
            sunday,
            sunday.add_days(1),
            sunday.add_days(2),
            sunday.add_days(3),
            sunday.add_days(4),
            sunday.add_days(5),
            sunday.add_days(6),
        ]
    }

    /// First day of `self`'s month.
    pub const fn start_of_month(self) -> Self {
        Self {
            year: self.year,
            month: self.month,
            day: 1,
        }
    }

    /// `"12月21日"`, or `"2025年12月21日"` when in a different year than `now`.
    pub fn name_zh_tw(self, now: Self) -> String {
        if self.year == now.year {
            format!("{}月{}日", self.month, self.day)
        } else {
            format!("{}年{}月{}日", self.year, self.month, self.day)
        }
    }

    /// `"12月21日 星期日"`.
    pub fn title_zh_tw(self, now: Self) -> String {
        format!("{} {}", self.name_zh_tw(now), self.weekday_zh_tw())
    }

    /// `"12月"`, or `"2025年12月"` when in a different year than `now`.
    pub fn month_zh_tw(self, now: Self) -> String {
        if self.year == now.year {
            format!("{}月", self.month)
        } else {
            format!("{}年{}月", self.year, self.month)
        }
    }

    /// Matches iOS `Day.label(of:now:)`: `昨天`, `今天`, `明天`, weekday for `+2..=6`, or date.
    pub fn label_zh_tw(self, now: Self) -> String {
        match now.days_until(self) {
            -1 => "昨天".to_owned(),
            0 => "今天".to_owned(),
            1 => "明天".to_owned(),
            2..=6 => self.weekday_zh_tw().to_owned(),
            _ => self.name_zh_tw(now),
        }
    }

    /// Matches iOS `Day.pastLabel(of:now:)`: `昨天`, `星期X` (this Mon-Sun week), `上星期X` (prev week), or date.
    pub fn past_label_zh_tw(self, now: Self) -> String {
        if self.days_until(now) == 1 {
            return "昨天".to_owned();
        }
        // Monday of `now`'s ISO week (Monday-first).
        let days_since_mon = ((now.weekday_sun0() as i64) + 6) % 7;
        let monday = now.add_days(-days_since_mon);
        match self.days_until(monday) {
            d if d <= 0 => self.weekday_zh_tw().to_owned(),
            1..=7 => format!("上{}", self.weekday_zh_tw()),
            _ => self.name_zh_tw(now),
        }
    }

    /// Matches iOS `Day.relativeLabel(of:now:)`: short relative label if distinct from date, else weekday.
    pub fn relative_label_zh_tw(self, now: Self) -> String {
        let label = if now.days_until(self) < 0 {
            self.past_label_zh_tw(now)
        } else {
            self.label_zh_tw(now)
        };
        if label == self.name_zh_tw(now) {
            self.weekday_zh_tw().to_owned()
        } else {
            label
        }
    }
}

/// Number of days in Gregorian `(year, month)`.
pub const fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Relative workspace path for a day's diary or quick thoughts (`日記/2026-12-21.md`).
pub fn day_path(date: DateKey, part: DayPart) -> String {
    format!("{}/{}.md", part.folder(), date.stamp())
}

/// Identify whether a workspace-relative path (using `/` or `\`) is a diary or quick-thought file.
pub fn day_place(rel_path: &str) -> Option<(DateKey, DayPart)> {
    let normalized = rel_path.replace('\\', "/");
    let normalized = normalized.trim_start_matches('/');
    let (folder, file) = normalized.rsplit_once('/')?;
    let stem = file.strip_suffix(".md")?;
    let part = match folder {
        "日記" => DayPart::Diary,
        "日記/隨手記" => DayPart::Thoughts,
        _ => return None,
    };
    let date = DateKey::parse(stem)?;
    Some((date, part))
}

/// Return the date if `rel_path` is a diary note (`日記/YYYY-MM-DD.md`), else `None`.
pub fn diary_date(rel_path: &str) -> Option<DateKey> {
    day_place(rel_path).and_then(|(d, part)| (part == DayPart::Diary).then_some(d))
}

/// One jotted-down quick thought inside `日記/隨手記/YYYY-MM-DD.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thought {
    /// Stable identity `"{note}#{source}#{count}"` for safe concurrent edits.
    pub id: String,
    /// Relative path of the thoughts file.
    pub note: String,
    /// Byte range inside the file text (without trailing whitespace/newlines).
    pub range: Range<usize>,
    /// Leading `HH:MM` timestamp, or `None` for content before the first timestamp.
    pub time: Option<String>,
    /// Body text without the leading timestamp.
    pub text: String,
}

impl Thought {
    /// Parse all thoughts from `text` matching `ios/Dayleaf/Core/Thought.swift`.
    pub fn parse_all(text: &str, note: &str) -> Vec<Self> {
        let mut thoughts = Vec::new();
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut start = 0usize;

        let mut finish = |start_idx: usize, end_idx: usize| {
            let written = &text[start_idx..end_idx];
            let source = written.trim_end_matches(char::is_whitespace);
            let parsed_time = leading_time(source);
            let skip = parsed_time.map_or(0, |(_, mark_len)| mark_len);
            let body = source[skip..].trim();
            if body.is_empty() {
                return;
            }
            let count = *seen
                .entry(source.to_owned())
                .and_modify(|c| *c += 1)
                .or_insert(0);
            thoughts.push(Self {
                id: format!("{note}#{source}#{count}"),
                note: note.to_owned(),
                range: start_idx..start_idx + source.len(),
                time: parsed_time.map(|(t, _)| t.to_owned()),
                text: body.to_owned(),
            });
        };

        let mut follows_blank = true;
        let mut idx = 0usize;
        while idx < text.len() {
            let next_nl = text[idx..].find('\n').map_or(text.len(), |n| idx + n + 1);
            let line = &text[idx..next_nl];
            if follows_blank && idx > start && leading_time(line).is_some() {
                finish(start, idx);
                start = idx;
            }
            follows_blank = line.chars().all(char::is_whitespace);
            idx = next_nl;
        }
        finish(start, text.len());
        thoughts
    }

    /// Format a thought entry (`HH:MM body`), placing standalone web URLs into their own paragraphs.
    pub fn format_source(body: &str, time: Option<&str>) -> String {
        let spaced = web_link::with_links_apart(body);
        match time {
            Some(t) if !t.is_empty() => format!("{t} {spaced}"),
            _ => spaced,
        }
    }
}

/// Match a leading `HH:MM` followed by whitespace or end-of-line; returns `(time_str, consumed_bytes)`.
pub fn leading_time(line: &str) -> Option<(&str, usize)> {
    let b = line.as_bytes();
    if b.len() < 5
        || !b[0].is_ascii_digit()
        || !b[1].is_ascii_digit()
        || b[2] != b':'
        || !b[3].is_ascii_digit()
        || !b[4].is_ascii_digit()
    {
        return None;
    }
    let rest = &line[5..];
    if rest.is_empty() {
        return Some((&line[0..5], 5));
    }
    let mut consumed = 5;
    for ch in rest.chars() {
        if ch.is_whitespace() {
            consumed += ch.len_utf8();
        } else {
            break;
        }
    }
    (consumed > 5).then_some((&line[0..5], consumed))
}

/// Replace the thought identified by `thought_id` with `new_body` (preserving its `HH:MM` prefix).
///
/// Returns `None` if the thought no longer matches (e.g. modified concurrently by sync).
pub fn replace_thought(
    content: &str,
    note: &str,
    thought_id: &str,
    new_body: &str,
) -> Option<String> {
    let found = Thought::parse_all(content, note)
        .into_iter()
        .find(|t| t.id == thought_id)?;
    let replacement = Thought::format_source(new_body.trim(), found.time.as_deref());
    let mut out = String::with_capacity(content.len() + replacement.len());
    out.push_str(&content[..found.range.start]);
    out.push_str(&replacement);
    out.push_str(&content[found.range.end..]);
    Some(out)
}

/// Remove the thought identified by `thought_id` and tidy surrounding blank lines.
///
/// Returns `None` if the thought no longer matches. Returns `Some(String::new())` when all thoughts are gone.
pub fn remove_thought(content: &str, note: &str, thought_id: &str) -> Option<String> {
    let found = Thought::parse_all(content, note)
        .into_iter()
        .find(|t| t.id == thought_id)?;
    let before = content[..found.range.start].trim_end_matches(char::is_whitespace);
    let after = content[found.range.end..].trim_start_matches(char::is_whitespace);
    let out = match (before.is_empty(), after.is_empty()) {
        (true, true) => String::new(),
        (true, false) => format!("{}\n", after.trim_end_matches('\n')),
        (false, true) => format!("{before}\n"),
        (false, false) => format!("{before}\n\n{}\n", after.trim_end_matches('\n')),
    };
    Some(out)
}

/// Append Markdown `blocks` to `existing`. Consecutive list items join with `\n`; otherwise `\n\n`.
pub fn append_blocks(existing: &str, blocks: &str) -> String {
    let old = existing.trim_end_matches(char::is_whitespace);
    let new = blocks.trim_matches(['\r', '\n']);
    if old.is_empty() {
        return format!("{new}\n");
    }
    let joins = old.lines().last().is_some_and(is_list_item_line)
        && new.lines().next().is_some_and(is_list_item_line);
    if joins {
        format!("{old}\n{new}\n")
    } else {
        format!("{old}\n\n{new}\n")
    }
}

fn is_list_item_line(line: &str) -> bool {
    let trimmed = line.trim_start_matches([' ', '\t']);
    if trimmed.starts_with("- ") || trimmed.starts_with("* ") || trimmed.starts_with("+ ") {
        return true;
    }
    let digits = trimmed.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits > 0 {
        let rest = &trimmed[digits..];
        return rest.starts_with(". ") || rest.starts_with(") ");
    }
    false
}

/// Preserve original UTF-8 BOM and line endings (`\r\n` vs `\n`) across text transforms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextFormat {
    /// Whether the file began with U+FEFF.
    pub bom: bool,
    /// Whether the file used CRLF (`\r\n`).
    pub crlf: bool,
}

impl TextFormat {
    /// Detect BOM and line-ending style and return `(format, normalized_lf_text)`.
    pub fn decode(raw: &str) -> (Self, String) {
        let (bom, rest) = match raw.strip_prefix('\u{FEFF}') {
            Some(stripped) => (true, stripped),
            None => (false, raw),
        };
        let crlf = rest.contains("\r\n");
        let normalized = if crlf {
            rest.replace("\r\n", "\n")
        } else {
            rest.to_owned()
        };
        (Self { bom, crlf }, normalized)
    }

    /// Re-apply original BOM and line endings to `lf_text`.
    pub fn encode(self, lf_text: &str) -> String {
        let mut out = String::with_capacity(lf_text.len() + 8);
        if self.bom {
            out.push('\u{FEFF}');
        }
        if self.crlf {
            out.push_str(&lf_text.replace('\n', "\r\n"));
        } else {
            out.push_str(lf_text);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_words_and_next_monday_match_ios_library_tests() {
        let monday = DateKey::parse("2026-12-21").unwrap();
        let labels: Vec<_> = [-2, -1, 0, 1, 3, 7]
            .into_iter()
            .map(|d| monday.add_days(d).label_zh_tw(monday))
            .collect();
        assert_eq!(
            labels,
            ["12月19日", "昨天", "今天", "明天", "星期四", "12月28日"]
        );

        for (offset, next) in [(-1, 0), (0, 7), (1, 7), (5, 7)] {
            assert_eq!(monday.add_days(offset).next_monday(), monday.add_days(next));
        }

        let past: Vec<_> = [-1, -2, -7, -8]
            .into_iter()
            .map(|d| monday.add_days(d).past_label_zh_tw(monday))
            .collect();
        assert_eq!(past, ["昨天", "上星期六", "上星期一", "12月13日"]);
        assert_eq!(monday.past_label_zh_tw(monday.add_days(2)), "星期一");

        let rel: Vec<_> = [-8, -2, 0, 1, 9]
            .into_iter()
            .map(|d| monday.add_days(d).relative_label_zh_tw(monday))
            .collect();
        assert_eq!(rel, ["星期日", "上星期六", "今天", "明天", "星期三"]);
    }

    #[test]
    fn day_place_accepts_only_valid_exact_folders_and_dates() {
        assert_eq!(
            day_place("日記/2026-12-21.md"),
            Some((DateKey::new(2026, 12, 21).unwrap(), DayPart::Diary))
        );
        assert_eq!(
            day_place("日記\\隨手記\\2026-12-21.md"),
            Some((DateKey::new(2026, 12, 21).unwrap(), DayPart::Thoughts))
        );
        assert_eq!(day_place("日記/2026-02-30.md"), None);
        assert_eq!(day_place("日記/舊的/2026-12-01.md"), None);
    }

    #[test]
    fn thoughts_parse_replace_and_remove_match_ios() {
        let text = "沒有時間的\n\n09:05 第一則\n10:00 還是第一則\n\n第二段\n\n14:20 https://example.com/a\n";
        let thoughts = Thought::parse_all(text, "a.md");
        assert_eq!(
            thoughts
                .iter()
                .map(|t| t.time.as_deref())
                .collect::<Vec<_>>(),
            [None, Some("09:05"), Some("14:20")]
        );
        assert_eq!(
            thoughts.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(),
            [
                "沒有時間的",
                "第一則\n10:00 還是第一則\n\n第二段",
                "https://example.com/a"
            ]
        );
        assert_eq!(
            &text[thoughts[2].range.clone()],
            "14:20 https://example.com/a"
        );
        assert!(Thought::parse_all("\n09:05 \n", "a.md").is_empty());

        let edited = replace_thought(text, "a.md", &thoughts[2].id, "腳步聲").unwrap();
        assert!(edited.ends_with("14:20 腳步聲\n"));

        let removed = remove_thought(&edited, "a.md", &thoughts[0].id).unwrap();
        assert!(removed.starts_with("09:05 第一則"));
    }

    #[test]
    fn text_format_preserves_bom_and_crlf() {
        let raw = "\u{FEFF}# 題🐈\r\n\r\n- [ ] 買貓砂\r\n";
        let (fmt, lf) = TextFormat::decode(raw);
        assert!(fmt.bom);
        assert!(fmt.crlf);
        assert_eq!(
            fmt.encode(&lf.replace("[ ]", "[x]")),
            "\u{FEFF}# 題🐈\r\n\r\n- [x] 買貓砂\r\n"
        );
    }
}
