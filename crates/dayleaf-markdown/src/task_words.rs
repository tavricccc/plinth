//! Reads dates and tags out of what someone types, and writes dates the way people say them.
//!
//! The same rules as `cloud/dayleaf-sync-worker/public/js/words.mjs`.

use crate::daily::DateKey;
use crate::todos::is_valid_tag;

/// A typed task, taken apart.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TaskWords {
    /// What is left without the date and the tags.
    pub body: String,
    /// The day it is due.
    pub day: Option<DateKey>,
    /// Tags in the order they were typed, without `#`.
    pub tags: Vec<String>,
}

/// Reads `交作業 明天 #學校` as `交作業`, tomorrow, `學校`.
///
/// A date counts at the start or the end only, so that a word in the middle of a sentence stays
/// one, and only while something else is left to do.
pub fn read_task(text: &str, today: DateKey) -> TaskWords {
    let mut tags: Vec<String> = Vec::new();
    let mut words: Vec<&str> = Vec::new();
    for word in text.split_whitespace() {
        match word.strip_prefix('#').filter(|tag| is_valid_tag(tag)) {
            Some(tag) if tags.iter().any(|known| known == tag) => {}
            Some(tag) => tags.push(tag.to_owned()),
            None => words.push(word),
        }
    }
    let body = words.join(" ");
    let found = FORMS
        .iter()
        .find_map(|form| at_start(&body, today, *form).or_else(|| at_end(&body, today, *form)));
    match found {
        Some((day, body)) => TaskWords {
            body,
            day: Some(day),
            tags,
        },
        None => TaskWords {
            body,
            day: None,
            tags,
        },
    }
}

/// `今天`, `明天`, `星期三` within a week, else the date with its year when it is another one.
pub fn day_name(day: DateKey, today: DateKey) -> String {
    match today.days_until(day) {
        -1 => "昨天".to_owned(),
        0 => "今天".to_owned(),
        1 => "明天".to_owned(),
        2 => "後天".to_owned(),
        3..=6 => day.weekday_zh_tw().to_owned(),
        _ => day.name_zh_tw(today),
    }
}

/// A task the way someone would type it, so that [`read_task`] reads the same out of it again.
/// `None` when its words would be read as something else.
pub fn write_task(words: &TaskWords, today: DateKey) -> Option<String> {
    let mut text = words.body.clone();
    for tag in &words.tags {
        text += &format!(" #{tag}");
    }
    if let Some(day) = words.day {
        let away = today.days_until(day);
        text += &match away {
            0 => " 今天".to_owned(),
            1 => " 明天".to_owned(),
            2 => " 後天".to_owned(),
            3..=300 => format!(" {}/{}", day.month, day.day),
            _ => format!(" {}", day.stamp()),
        };
    }
    (read_task(&text, today) == *words).then_some(text)
}

/// Reads a date at the very start of the text: the day, or `None` when it is no real one, and how
/// many bytes it takes.
type Form = fn(&str, DateKey) -> Option<(Option<DateKey>, usize)>;

/// Tried in this order; the first that finds a day wins.
const FORMS: [Form; 7] = [
    |s, today| named(s, today, &["大後天"], 3),
    |s, today| named(s, today, &["後天"], 2),
    |s, today| named(s, today, &["明天", "明日"], 1),
    |s, today| named(s, today, &["今天", "今日", "今晚"], 0),
    weekday,
    stamp,
    month_day,
];

fn at_start(body: &str, today: DateKey, form: Form) -> Option<(DateKey, String)> {
    let (day, len) = form(body, today)?;
    let rest = &body[len..];
    if rest.starts_with(|c: char| c.is_ascii_digit() || c == '/') {
        return None;
    }
    let rest = rest.trim();
    Some((day?, rest.to_owned())).filter(|(_, rest)| !rest.is_empty())
}

fn at_end(body: &str, today: DateKey, form: Form) -> Option<(DateKey, String)> {
    let (rest, last) = body.rsplit_once(' ')?;
    let (day, len) = form(last, today)?;
    (len == last.len()).then_some((day?, rest.to_owned()))
}

fn named(s: &str, today: DateKey, names: &[&str], away: i64) -> Option<(Option<DateKey>, usize)> {
    let name = names.iter().find(|name| s.starts_with(**name))?;
    Some((Some(today.add_days(away)), name.len()))
}

/// `週三` is the next one, today included; `下週三` is that of the week after this one, which
/// starts on Monday.
fn weekday(s: &str, today: DateKey) -> Option<(Option<DateKey>, usize)> {
    let (next, rest) = match s.strip_prefix('下') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    let rest = ["週", "周", "星期", "禮拜"]
        .iter()
        .find_map(|week| rest.strip_prefix(week))?;
    let name = rest.chars().next()?;
    let wanted = "一二三四五六日"
        .chars()
        .position(|day| day == if name == '天' { '日' } else { name })? as i64;
    let now = (i64::from(today.weekday_sun0()) + 6) % 7;
    let away = if next {
        7 - now + wanted
    } else {
        (wanted - now + 7) % 7
    };
    let len = s.len() - rest.len() + name.len_utf8();
    Some((Some(today.add_days(away)), len))
}

/// `2027-02-01` or `@2027-02-01`.
fn stamp(s: &str, _: DateKey) -> Option<(Option<DateKey>, usize)> {
    let date = s.strip_prefix('@').unwrap_or(s).get(..10)?;
    let shaped = date.bytes().enumerate().all(|(i, b)| match i {
        4 | 7 => b == b'-',
        _ => b.is_ascii_digit(),
    });
    shaped.then(|| {
        (
            DateKey::parse(date),
            s.len() - s.trim_start_matches('@').len() + 10,
        )
    })
}

/// `1/5`, `1月5日`: this year, or the next when it is over already.
fn month_day(s: &str, today: DateKey) -> Option<(Option<DateKey>, usize)> {
    let (month, rest) = number(s)?;
    let rest = rest.strip_prefix(['/', '月'])?;
    let (day, rest) = number(rest)?;
    let rest = rest.strip_prefix('日').unwrap_or(rest);
    let of = |year| DateKey::new(year, month, day);
    let date = of(today.year).and_then(|date| {
        if date < today {
            of(today.year + 1)
        } else {
            Some(date)
        }
    });
    Some((date, s.len() - rest.len()))
}

/// One or two digits at the start, and what comes after them.
fn number(s: &str) -> Option<(u32, &str)> {
    let digits = s.bytes().take(2).take_while(u8::is_ascii_digit).count();
    Some((s[..digits].parse().ok()?, &s[digits..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(stamp: &str) -> DateKey {
        DateKey::parse(stamp).unwrap()
    }

    /// A Sunday.
    fn today() -> DateKey {
        date("2026-12-27")
    }

    #[test]
    fn dates_and_tags_are_taken_out_of_a_task() {
        for (typed, body, day, tags) in [
            (
                "交作業 明天 #學校",
                "交作業",
                Some("2026-12-28"),
                &["學校"][..],
            ),
            ("明天交作業", "交作業", Some("2026-12-28"), &[]),
            ("大後天 還書", "還書", Some("2026-12-30"), &[]),
            ("週三 開會", "開會", Some("2026-12-30"), &[]),
            ("開會 下週三", "開會", Some("2026-12-30"), &[]),
            ("禮拜天 休息", "休息", Some("2026-12-27"), &[]),
            ("繳費 1/5", "繳費", Some("2027-01-05"), &[]),
            ("買票 12月30日", "買票", Some("2026-12-30"), &[]),
            ("買票 @2027-02-01", "買票", Some("2027-02-01"), &[]),
            ("#家  買菜 #家 #市場", "買菜", None, &["家", "市場"]),
        ] {
            let read = read_task(typed, today());
            assert_eq!(read.body, body, "{typed}");
            assert_eq!(read.day, day.map(date), "{typed}");
            assert_eq!(read.tags, tags, "{typed}");
        }
    }

    #[test]
    fn a_task_is_written_as_it_would_be_typed() {
        for (typed, written) in [
            ("明天交作業 #學校", "交作業 #學校 明天"),
            ("繳費 1/5", "繳費 1/5"),
            ("還書 2026-12-20", "還書 2026-12-20"),
            ("讀書", "讀書"),
        ] {
            let words = read_task(typed, today());
            assert_eq!(write_task(&words, today()).as_deref(), Some(written));
        }
        let misread = TaskWords {
            body: "明天的報告".to_owned(),
            ..TaskWords::default()
        };
        assert_eq!(write_task(&misread, today()), None);
    }

    #[test]
    fn words_that_belong_to_the_sentence_stay() {
        for typed in [
            "準備明天的報告",
            "明天",
            "1月5日",
            "讀 C#",
            "買 2/30",
            "1/50 份問卷",
            "",
        ] {
            let read = read_task(typed, today());
            assert_eq!(read.body, typed);
            assert_eq!((read.day, read.tags.len()), (None, 0), "{typed}");
        }
    }

    #[test]
    fn days_are_named_the_way_people_say_them() {
        for (day, name) in [
            ("2026-12-26", "昨天"),
            ("2026-12-27", "今天"),
            ("2026-12-28", "明天"),
            ("2026-12-29", "後天"),
            ("2026-12-30", "星期三"),
            ("2026-12-20", "12月20日"),
            ("2027-02-01", "2027年2月1日"),
        ] {
            assert_eq!(day_name(date(day), today()), name);
        }
    }
}
