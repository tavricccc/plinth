//! Ranking for the note search: titles first, then folders, then titles with a small slip in them.
//!
//! Each word of the query has to be found. A word matches the title or a folder as it is written,
//! the title with letters left out (`mtg` finds `Meeting`), or the title with one mistake, such as
//! 會議記錄 for 會議紀錄.

use super::IndexedFile;
use super::fuzzy::fold;

/// How a note matched; the earlier kinds are listed first.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum NoteMatchKind {
    /// The whole title.
    Exact,
    /// The start of the title.
    Prefix,
    /// A part of the title.
    Title,
    /// Every word is in the title, in any order.
    Words,
    /// Letters left out.
    Letters,
    /// At least one word is only in the folder.
    Folder,
    /// One wrong, missing, extra or swapped letter.
    Slip,
}

/// A note that matched a query.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoteMatch {
    /// The sort key: the smallest is the best match.
    pub rank: (NoteMatchKind, u32),
    /// The matched characters, as indices into the characters of the path.
    pub marks: Vec<usize>,
}

/// A query prepared once and matched against many notes.
pub struct NoteQuery {
    phrase: Vec<char>,
    words: Vec<Vec<char>>,
}

type Hit = (NoteMatchKind, u32, Vec<usize>);

impl NoteQuery {
    /// Words are separated by spaces or path separators; upper and lower case are the same.
    pub fn new(query: &str) -> NoteQuery {
        let phrase: Vec<char> = query.trim().chars().map(fold).collect();
        let words = phrase
            .split(|c| c.is_whitespace() || matches!(c, '/' | '\\'))
            .filter(|word| !word.is_empty())
            .map(<[char]>::to_vec)
            .collect();
        NoteQuery { phrase, words }
    }

    /// Whether there is nothing to look for.
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Matches the title and, unless `title_only`, the folders of `note`.
    pub fn matches(&self, note: IndexedFile<'_>, title_only: bool) -> Option<NoteMatch> {
        if self.is_empty() {
            return None;
        }
        let original: Vec<char> = note.path.chars().collect();
        let path: Vec<char> = original.iter().copied().map(fold).collect();
        let name_at = path.len() - note.name.chars().count();
        // The extension only counts when the query spells it out.
        let title_end = match path[name_at..].iter().rposition(|&c| c == '.') {
            Some(dot) if dot > 0 && !self.phrase.contains(&'.') => name_at + dot,
            _ => path.len(),
        };
        let title = &path[name_at..title_end];

        if let Some(at) = find(title, &self.phrase) {
            let kind = match at {
                0 if title.len() == self.phrase.len() => NoteMatchKind::Exact,
                0 => NoteMatchKind::Prefix,
                _ => NoteMatchKind::Title,
            };
            return Some(NoteMatch {
                rank: (kind, cost(at, title, self.phrase.len())),
                marks: (name_at + at..name_at + at + self.phrase.len()).collect(),
            });
        }

        let mut rank = (NoteMatchKind::Words, 0);
        let mut marks = Vec::new();
        for word in &self.words {
            let in_title = find(title, word)
                .map(|at| {
                    let cost = cost(at, title, word.len());
                    (NoteMatchKind::Words, cost, (at..at + word.len()).collect())
                })
                .or_else(|| letters(title, &original[name_at..title_end], word));
            let (kind, cost, found, from) = if let Some((kind, cost, found)) = in_title {
                (kind, cost, found, name_at)
            } else if !title_only && let Some(at) = find(&path[..name_at], word) {
                let found = (at..at + word.len()).collect();
                (NoteMatchKind::Folder, path.len() as u32, found, 0)
            } else {
                let (kind, cost, found) = slip(title, word)?;
                (kind, cost, found, name_at)
            };
            rank.0 = rank.0.max(kind);
            rank.1 += cost;
            marks.extend(found.into_iter().map(|at| from + at));
        }
        marks.sort_unstable();
        marks.dedup();
        Some(NoteMatch { rank, marks })
    }
}

/// Matches near the start of a short title come first.
fn cost(at: usize, title: &[char], len: usize) -> u32 {
    (at * 4 + title.len().saturating_sub(len)) as u32
}

fn find(text: &[char], word: &[char]) -> Option<usize> {
    if word.is_empty() {
        return None;
    }
    text.windows(word.len()).position(|part| part == word)
}

fn is_cjk(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{323af}')
}

/// Finds the letters of `word` in order, close together or each at the start of a word, so that
/// letters scattered over a long title do not count.
fn letters(title: &[char], original: &[char], word: &[char]) -> Option<Hit> {
    let n = word.len();
    if n < 2 {
        return None;
    }
    let starts_word = |i: usize| {
        i == 0
            || !title[i - 1].is_alphanumeric()
            || original[i].is_uppercase() && original[i - 1].is_lowercase()
    };
    let walk = |from: usize, allowed: &dyn Fn(usize) -> bool| {
        let mut at = from;
        let mut found = Vec::with_capacity(n);
        for &c in word {
            let next = (at..title.len()).find(|&i| title[i] == c && allowed(i))?;
            found.push(next);
            at = next + 1;
        }
        Some(found)
    };
    let gaps = |found: &[usize]| found[n - 1] + 1 - found[0] - n;
    let done = |found: Vec<usize>| {
        let cost = cost(found[0], title, n) + 4 * gaps(&found) as u32;
        (NoteMatchKind::Letters, cost, found)
    };

    if let Some(found) = walk(0, &starts_word) {
        return Some(done(found));
    }
    let most = if word.iter().all(|&c| is_cjk(c)) {
        n
    } else if n >= 3 {
        n / 2
    } else {
        return None;
    };
    (0..title.len())
        .filter(|&i| title[i] == word[0])
        .filter_map(|i| walk(i, &|_| true))
        .filter(|found| gaps(found) <= most)
        .min_by_key(|found| gaps(found))
        .map(done)
}

/// Finds `word` in the title with one mistake. Short words are left alone: with one letter free,
/// they match almost anything.
fn slip(title: &[char], word: &[char]) -> Option<Hit> {
    let n = word.len();
    let latin = word.iter().all(char::is_ascii_alphabetic);
    let cjk = word.iter().all(|&c| is_cjk(c));
    let hit = |at: usize, len: usize| {
        let found = (at..at + len).collect();
        Some((NoteMatchKind::Slip, cost(at, title, len), found))
    };
    if latin && n >= 5 {
        // Whole words only: a piece of an unrelated long word is not a misspelling.
        let mut at = 0;
        for part in title.split(|c| !c.is_ascii_alphabetic()) {
            if one_edit(word, part) {
                return hit(at, part.len());
            }
            at += part.len() + 1;
        }
    } else if cjk && n >= 4 {
        for len in [n, n - 1, n + 1] {
            let found = title.windows(len).position(|part| one_edit(word, part));
            if let Some(at) = found {
                return hit(at, len);
            }
        }
    }
    None
}

/// Whether one insertion, deletion, replacement or swap of neighbours turns `a` into `b`.
fn one_edit(a: &[char], b: &[char]) -> bool {
    let same = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[same..], &b[same..]);
    match (a, b) {
        ([], []) => true,
        ([_, rest @ ..], _) if a.len() == b.len() + 1 => rest == b,
        (_, [_, rest @ ..]) if b.len() == a.len() + 1 => rest == a,
        ([x, rest_a @ ..], [y, rest_b @ ..]) if a.len() == b.len() => {
            rest_a == rest_b
                || matches!((rest_a, rest_b), ([p, ra @ ..], [q, rb @ ..]) if x == q && y == p && ra == rb)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str) -> IndexedFile<'_> {
        IndexedFile {
            path,
            name: path.rsplit('/').next().unwrap(),
        }
    }

    fn kind(query: &str, path: &str) -> Option<NoteMatchKind> {
        NoteQuery::new(query)
            .matches(file(path), false)
            .map(|found| found.rank.0)
    }

    #[test]
    fn better_matches_come_first() {
        use NoteMatchKind::*;
        assert_eq!(kind("會議紀錄", "工作/會議紀錄.md"), Some(Exact));
        assert_eq!(kind("會議", "工作/會議紀錄.md"), Some(Prefix));
        assert_eq!(kind("紀錄", "工作/會議紀錄.md"), Some(Title));
        assert_eq!(kind("紀錄 會議", "工作/會議紀錄.md"), Some(Words));
        assert_eq!(kind("會錄", "工作/會議紀錄.md"), Some(Letters));
        assert_eq!(kind("工作", "工作/會議紀錄.md"), Some(Folder));
        assert_eq!(kind("工作 會議", "工作/會議紀錄.md"), Some(Folder));
        assert_eq!(kind("工作/會議", "工作/會議紀錄.md"), Some(Folder));
        assert_eq!(kind("會議記錄", "工作/會議紀錄.md"), Some(Slip));
        assert_eq!(kind("旅行", "工作/會議紀錄.md"), None);
    }

    #[test]
    fn small_slips_are_forgiven_but_short_words_are_not() {
        use NoteMatchKind::*;
        // Wrong, missing, extra and swapped.
        assert_eq!(kind("meetimg", "Weekly Meeting.md"), Some(Slip));
        assert_eq!(kind("meetingg", "Weekly Meeting.md"), Some(Slip));
        assert_eq!(kind("meetign", "Weekly Meeting.md"), Some(Slip));
        assert_eq!(kind("讀書薈報", "2026 讀書會報.md"), Some(Slip));
        assert_eq!(kind("會議會紀錄", "會議紀錄.md"), Some(Slip));
        assert_eq!(kind("meat", "Meet.md"), None);
        assert_eq!(kind("會議室", "會議.md"), None);
        // Two mistakes are too many.
        assert_eq!(kind("maetimg", "Meeting.md"), None);
    }

    #[test]
    fn letters_must_be_close_or_start_words() {
        assert_eq!(
            kind("wm", "Weekly Meeting.md"),
            Some(NoteMatchKind::Letters)
        );
        assert_eq!(kind("meetng", "Meeting.md"), Some(NoteMatchKind::Letters));
        assert_eq!(kind("wkg", "Weekly Meeting.md"), None);
    }

    #[test]
    fn marks_point_into_the_path_and_the_extension_needs_a_dot() {
        let query = NoteQuery::new("紀錄 工作");
        let found = query.matches(file("工作/會議紀錄.md"), false).unwrap();
        assert_eq!(found.marks, [0, 1, 5, 6]);
        assert!(query.matches(file("工作/會議紀錄.md"), true).is_none());
        assert_eq!(kind("md", "a.md"), None);
        assert_eq!(kind("a.md", "a.md"), Some(NoteMatchKind::Exact));
    }
}
