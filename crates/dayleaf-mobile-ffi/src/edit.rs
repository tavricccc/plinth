//! Editing commands for the keyboard bar, Return and Delete, planned on the source text.

use std::ops::Range;

use dayleaf_markdown::note_links::WIKI_TARGET;
use dayleaf_markdown::{enter, format, paragraph, parse, task_markers};
use serde::Serialize;

use crate::last;
use crate::utf16::Utf16Index;

/// Replace `start..end` with `text`, then select `select_start..select_end` (UTF-16 offsets).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Edit {
    /// Start of the replaced range.
    pub start: usize,
    /// End of the replaced range.
    pub end: usize,
    /// Replacement.
    pub text: String,
    /// Start of the selection after the edit.
    pub select_start: usize,
    /// End of the selection after the edit.
    pub select_end: usize,
}

/// The same edit in byte offsets; `select` refers to the text after the edit.
pub(crate) struct Plan {
    pub(crate) range: Range<usize>,
    pub(crate) text: String,
    pub(crate) select: Range<usize>,
}

impl Plan {
    pub(crate) fn caret_after(range: Range<usize>, text: String) -> Self {
        let caret = range.start + text.len();
        Self {
            range,
            text,
            select: caret..caret,
        }
    }

    /// The edit in UTF-16 offsets; `index` is that of the text before it.
    pub(crate) fn resolve(self, index: &Utf16Index) -> Edit {
        let (start, end) = (index.utf16(self.range.start), index.utf16(self.range.end));
        let inserted = Utf16Index::new(&self.text);
        let after = |at: usize| match at.checked_sub(self.range.start) {
            None => index.utf16(at),
            Some(at) => match at.checked_sub(self.text.len()) {
                None => start + inserted.utf16(at),
                Some(at) => {
                    index.utf16(self.range.end + at) - end + start + inserted.utf16(usize::MAX)
                }
            },
        };
        Edit {
            start,
            end,
            select_start: after(self.select.start),
            select_end: after(self.select.end),
            text: self.text,
        }
    }
}

/// Plans `command` for the UTF-16 selection `start..end`; `None` means the default behaviour of
/// the text view applies, or that there is nothing to do.
pub fn edit(text: &str, start: usize, end: usize, command: &str) -> Option<Edit> {
    let index = Utf16Index::new(text);
    let from = index.byte(start);
    let selection = from..index.byte(end).max(from);
    let plan = match command {
        "bold" => inline(text, selection, "**"),
        "italic" => inline(text, selection, "*"),
        "strike" => inline(text, selection, "~~"),
        "highlight" => inline(text, selection, "=="),
        "code" => code(text, selection),
        "link" => Some(link(text, selection)),
        "heading1" => Some(heading(text, selection, 1)),
        "heading2" => Some(heading(text, selection, 2)),
        "heading3" => Some(heading(text, selection, 3)),
        "body" => Some(heading(text, selection, 0)),
        "bullet" => Some(list(text, selection, List::Bullet)),
        "ordered" => Some(list(text, selection, List::Ordered)),
        "task" => Some(list(text, selection, List::Task)),
        "quote" => Some(quote(text, selection)),
        "callout" => Some(callout(text, &selection)),
        "codeBlock" => Some(code_block(text, &selection)),
        "indent" => shift(text, selection, false),
        "outdent" => shift(text, selection, true),
        "toggleTask" => toggle_task(text, &selection),
        "return" => line_break(text, selection),
        "delete" => delete(text, &selection),
        _ => None,
    }?;

    Some(plan.resolve(&index))
}

/// Destination of the link at UTF-16 offset `at`.
pub fn link_at(text: &str, at: usize) -> Option<String> {
    let byte = Utf16Index::new(text).byte(at);
    let doc = parse(text);
    doc.links_with_ranges()
        .into_iter()
        .find(|(range, _)| range.start <= byte && byte <= range.end)
        .map(|(_, target)| {
            target
                .strip_prefix(WIKI_TARGET)
                .unwrap_or(target)
                .to_owned()
        })
}

/// Something that is being typed and can be completed from a list.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Trigger {
    /// `[[`, a link to a note; otherwise `/`, a command.
    pub link: bool,
    /// Where it starts, with the characters that opened it.
    pub start: usize,
    /// What has been typed of it so far.
    pub query: String,
}

/// Finds a [`Trigger`] at the end of `before`, the line up to the caret, with the rules of the
/// desktop app.
pub fn trigger(before: &str) -> Option<Trigger> {
    let (link, start, query) = match paragraph::wiki_link_target(before) {
        Some((at, paragraph::WikiTarget::Note)) => (true, at - 2, at),
        Some(_) => return None,
        None => {
            let at = paragraph::slash(before)?;
            (false, at, at + before[at..].chars().next()?.len_utf8())
        }
    };
    Some(Trigger {
        link,
        start: before[..start].encode_utf16().count(),
        query: before[query..].to_owned(),
    })
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| at + i)
}

/// Full lines touched by `selection`, without the final newline.
fn line_span(text: &str, selection: &Range<usize>) -> Range<usize> {
    let mut end = selection.end;
    // A selection that stops at the start of a line does not include that line.
    if end > selection.start && text[..end].ends_with('\n') {
        end -= 1;
    }
    line_start(text, selection.start)..line_end(text, end)
}

fn lines_above(text: &str, start: usize) -> impl Iterator<Item = &str> {
    text[..start].lines().rev().take(200)
}

/// Rewrites every line of `span`; the caret keeps its distance to the end of the line.
fn rewrite_lines(
    text: &str,
    selection: &Range<usize>,
    mut line: impl FnMut(&str, usize) -> String,
) -> Plan {
    let span = line_span(text, selection);
    let out: Vec<String> = text[span.clone()]
        .split('\n')
        .enumerate()
        .map(|(i, l)| line(l, i))
        .collect();
    let out = out.join("\n");
    let select = if selection.is_empty() {
        let tail = span.end - selection.end;
        let caret = (span.start + out.len())
            .saturating_sub(tail)
            .max(span.start);
        caret..caret
    } else {
        span.start..span.start + out.len()
    };
    Plan {
        range: span,
        text: out,
        select,
    }
}

fn inline(text: &str, selection: Range<usize>, mark: &str) -> Option<Plan> {
    let start = line_start(text, selection.start);
    if !text[selection.clone()].contains('\n') {
        let line = &text[start..line_end(text, selection.end)];
        let relative = selection.start - start..selection.end - start;
        let t = format::toggle(line, relative, mark);
        return Some(Plan {
            range: start + t.range.start..start + t.range.end,
            text: t.text,
            select: start + t.select.start..start + t.select.end,
        });
    }
    // Emphasis cannot span blocks: apply it to the body of each line.
    let body = |line: &str| enter::body_start(line)..line.trim_end().len();
    let target: Vec<&str> = text[line_span(text, &selection)]
        .split('\n')
        .filter(|line| !body(line).is_empty())
        .collect();
    if target.is_empty() {
        return None;
    }
    let enable = !target
        .iter()
        .all(|line| format::active(line, body(line), mark));
    Some(rewrite_lines(text, &selection, |line, _| {
        let range = body(line);
        if range.is_empty() {
            return line.to_owned();
        }
        let t = format::set_mark(line, range, mark, enable);
        format!(
            "{}{}{}",
            &line[..t.range.start],
            t.text,
            &line[t.range.end..]
        )
    }))
}

fn code(text: &str, selection: Range<usize>) -> Option<Plan> {
    if !text[selection.clone()].contains('\n') {
        return inline(text, selection, "`");
    }
    Some(code_block(text, &selection))
}

fn code_block(text: &str, selection: &Range<usize>) -> Plan {
    let span = line_span(text, selection);
    let body = &text[span.clone()];
    let start = span.start + "```\n".len();
    let select = if selection.is_empty() {
        let caret = start + selection.start - span.start;
        caret..caret
    } else {
        start..start + body.len()
    };
    Plan {
        text: format!("```\n{body}\n```"),
        select,
        range: span,
    }
}

fn link(text: &str, selection: Range<usize>) -> Plan {
    let label = &text[selection.clone()];
    if label.starts_with("http://") || label.starts_with("https://") {
        let caret = selection.start + 1;
        return Plan {
            text: format!("[]({label})"),
            range: selection,
            select: caret..caret,
        };
    }
    let caret = if label.is_empty() {
        selection.start + 1
    } else {
        selection.start + label.len() + 3
    };
    Plan {
        text: format!("[{label}]()"),
        range: selection,
        select: caret..caret,
    }
}

fn heading(text: &str, selection: Range<usize>, level: usize) -> Plan {
    let many = text[line_span(text, &selection)].contains('\n');
    rewrite_lines(text, &selection, |line, _| {
        if many && line.trim().is_empty() {
            return line.to_owned();
        }
        let at = enter::margins(line).0;
        let (quote, rest) = line.split_at(at);
        // A heading is not a list item: turning one on drops the list marker.
        let rest = if level > 0 {
            &line[enter::body_start(line)..]
        } else {
            rest
        };
        let old = enter::atx_heading_prefix_len(rest).unwrap_or(0);
        let same = level > 0 && rest[..old].matches('#').count() == level;
        let prefix = if level == 0 || same {
            String::new()
        } else {
            format!("{} ", "#".repeat(level))
        };
        format!("{quote}{prefix}{}", &rest[old..])
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum List {
    Bullet,
    Ordered,
    Task,
}

fn list_kind(line: &str) -> Option<List> {
    let prefix = enter::list_prefix(line)?;
    Some(if enter::task_body_start(line).is_some() {
        List::Task
    } else if line[prefix].starts_with(|c: char| c.is_ascii_digit()) {
        List::Ordered
    } else {
        List::Bullet
    })
}

fn list(text: &str, selection: Range<usize>, kind: List) -> Plan {
    let span = line_span(text, &selection);
    let many = text[span.clone()].contains('\n');
    let skip = |line: &str| many && line.trim().is_empty();
    let remove = text[span]
        .split('\n')
        .filter(|line| !skip(line))
        .all(|line| list_kind(line) == Some(kind));
    let mut number = 0;
    rewrite_lines(text, &selection, |line, _| {
        if skip(line) {
            return line.to_owned();
        }
        let (quote, indent) = enter::margins(line);
        let mut body = &line[enter::body_start(line).max(quote + indent)..];
        if let Some(len) = enter::atx_heading_prefix_len(body) {
            body = &body[len..];
        }
        number += 1;
        let marker = match kind {
            _ if remove => String::new(),
            List::Bullet => "- ".to_owned(),
            List::Ordered => format!("{number}. "),
            List::Task => "- [ ] ".to_owned(),
        };
        format!("{}{marker}{body}", &line[..quote + indent])
    })
}

/// `line` without its outermost quote mark.
fn unquoted(line: &str) -> &str {
    let rest = line.trim_start();
    let rest = rest.strip_prefix('>').unwrap_or(rest);
    rest.strip_prefix(' ').unwrap_or(rest)
}

/// Full lines touched by `selection`, extended to the whole quote they are part of.
fn quote_span(text: &str, selection: &Range<usize>) -> Range<usize> {
    let quoted = |line: &str| enter::margins(line).0 > 0;
    let mut span = line_span(text, selection);
    while span.start > 0 && quoted(&text[span.start..]) {
        let above = line_start(text, span.start - 1);
        if !quoted(&text[above..span.start - 1]) {
            break;
        }
        span.start = above;
    }
    while span.end < text.len() && quoted(&text[line_start(text, span.end)..span.end]) {
        let below = line_end(text, span.end + 1);
        if !quoted(&text[span.end + 1..below]) {
            break;
        }
        span.end = below;
    }
    span
}

fn is_callout(text: &str, span: &Range<usize>) -> bool {
    let first = text[span.clone()].split('\n').next().unwrap_or_default();
    enter::margins(first).0 > 0 && unquoted(first).starts_with("[!")
}

/// Turns lines or a quote into a callout, and a callout back into plain lines.
fn callout(text: &str, selection: &Range<usize>) -> Plan {
    let span = quote_span(text, selection);
    let remove = is_callout(text, &span);
    let mut out = if remove {
        Vec::new()
    } else {
        vec!["> [!TIP]".to_owned()]
    };
    let lines = text[span.clone()].split('\n');
    out.extend(lines.skip(usize::from(remove)).map(|line| {
        if remove {
            unquoted(line).to_owned()
        } else {
            format!("> {}", unquoted(line))
        }
    }));
    replace_quote(selection, span, &out)
}

/// Replaces `span` with `lines`; a caret ends up at the end of them.
fn replace_quote(selection: &Range<usize>, span: Range<usize>, lines: &[String]) -> Plan {
    let text = lines.join("\n");
    let end = span.start + text.len();
    Plan {
        select: if selection.is_empty() {
            end..end
        } else {
            span.start..end
        },
        text,
        range: span,
    }
}

fn quote(text: &str, selection: Range<usize>) -> Plan {
    let whole = quote_span(text, &selection);
    if is_callout(text, &whole) {
        let lines = text[whole.clone()].split('\n').skip(1);
        let lines: Vec<String> = lines.map(str::to_owned).collect();
        return replace_quote(&selection, whole, &lines);
    }
    let quoted = text[line_span(text, &selection)]
        .split('\n')
        .all(|line| enter::margins(line).0 > 0);
    rewrite_lines(text, &selection, |line, _| {
        if !quoted {
            return format!("> {line}");
        }
        let rest = line.trim_start().trim_start_matches('>');
        rest.strip_prefix(' ').unwrap_or(rest).to_owned()
    })
}

fn shift(text: &str, selection: Range<usize>, outdent: bool) -> Option<Plan> {
    let span = line_span(text, &selection);
    text[span.clone()]
        .split('\n')
        .any(|line| enter::list_prefix(line).is_some())
        .then(|| {
            let mut done: Vec<String> = Vec::new();
            rewrite_lines(text, &selection, |line, _| {
                let above = done
                    .iter()
                    .rev()
                    .map(String::as_str)
                    .chain(lines_above(text, span.start));
                let next = match enter::shift(line, above, outdent) {
                    Some((range, indent)) => {
                        format!("{}{indent}{}", &line[..range.start], &line[range.end..])
                    }
                    None => line.to_owned(),
                };
                done.push(next.clone());
                next
            })
        })
}

fn toggle_task(text: &str, selection: &Range<usize>) -> Option<Plan> {
    let line = line_start(text, selection.start)..line_end(text, selection.start);
    let (at, checked) = task_markers(text).find(|(at, _)| line.contains(at))?;
    Some(Plan {
        range: at + 1..at + 2,
        text: if checked { " " } else { "x" }.to_owned(),
        select: selection.clone(),
    })
}

/// Whether `at` lies in prose, where Return and Delete follow the block structure.
fn in_prose(text: &str, at: usize) -> bool {
    last::with(text, |last::Note { doc, .. }| {
        let body = doc.properties.as_ref().map_or(0, |(end, _)| *end);
        at >= body
            && !doc
                .leaves
                .iter()
                .any(|leaf| !leaf.prose && leaf.range.start < at && at <= leaf.range.end)
    })
}

fn line_break(text: &str, selection: Range<usize>) -> Option<Plan> {
    if !in_prose(text, selection.start) {
        return None;
    }
    let start = line_start(text, selection.start);
    let end = line_end(text, selection.end);
    let (before, after) = (&text[start..selection.start], &text[selection.end..end]);
    let next = match text.get(end + 1..).and_then(|rest| rest.lines().next()) {
        Some(line) if !line.trim().is_empty() => enter::NextLine::Block,
        _ => enter::NextLine::BlankOrEnd,
    };
    let (edit, trailing) = enter::enter(before, after, next, lines_above(text, start));
    let mut plan = Plan::caret_after(
        selection.start - edit.before..(selection.end + edit.after).min(text.len()),
        edit.text,
    );
    plan.text.push_str(trailing);

    // Keep the numbers of the following items in step with the inserted one.
    if plan.text.contains('\n') && end < text.len() {
        let item = plan.text.rsplit('\n').next().unwrap_or_default().to_owned();
        let below: Vec<&str> = text[end + 1..].split('\n').collect();
        let mut line_at = end + 1;
        let mut line = 0;
        for (i, range, number) in enter::renumber(&item, below.iter().copied()) {
            while line < i {
                line_at += below[line].len() + 1;
                line += 1;
            }
            plan.text
                .push_str(&text[plan.range.end..line_at + range.start]);
            plan.text.push_str(&number.to_string());
            plan.range.end = line_at + range.end;
        }
    }
    Some(plan)
}

fn delete(text: &str, selection: &Range<usize>) -> Option<Plan> {
    let at = selection.start;
    if !selection.is_empty() || !in_prose(text, at) {
        return None;
    }
    let start = line_start(text, at);
    let (before, after) = (&text[start..at], &text[at..line_end(text, at)]);
    if let Some(edit) =
        enter::backspace_empty_task(before, after).or_else(|| enter::backspace(before))
    {
        return Some(Plan::caret_after(
            at - edit.before..at + edit.after,
            edit.text,
        ));
    }
    // At the start of a paragraph, take the separating blank line along with the line break.
    if before.is_empty() && text[..start].ends_with("\n\n") {
        return Some(Plan::caret_after(start - 2..start, String::new()));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs `command` on text where `|` marks the caret or both ends of the selection.
    fn run(marked: &str, command: &str) -> String {
        let parts: Vec<&str> = marked.split('|').collect();
        let text = parts.concat();
        let units = |s: &str| s.encode_utf16().count();
        let start = units(parts[0]);
        let end = if parts.len() > 2 {
            start + units(parts[1])
        } else {
            start
        };
        let Some(edit) = edit(&text, start, end, command) else {
            return "default".to_owned();
        };
        let mut out: Vec<u16> = text.encode_utf16().collect();
        out.splice(edit.start..edit.end, edit.text.encode_utf16());
        if edit.select_end != edit.select_start {
            out.insert(edit.select_end, u16::from(b'|'));
        }
        out.insert(edit.select_start, u16::from(b'|'));
        String::from_utf16(&out).expect("edit on char boundary")
    }

    #[test]
    fn inline_formats_toggle() {
        assert_eq!(run("貓🐈|粗體|字", "bold"), "貓🐈**|粗體|**字");
        assert_eq!(run("貓**|粗體|**字", "bold"), "貓|粗體|字");
        assert_eq!(run("字|", "italic"), "字*|*");
        assert_eq!(run("|- 一\n- 二|", "bold"), "|- **一**\n- **二**|");
        assert_eq!(run("|- **一**\n- **二**|", "bold"), "|- 一\n- 二|");
        assert_eq!(run("|a\nb|", "code"), "```\n|a\nb|\n```");
    }

    #[test]
    fn block_formats_replace_each_other() {
        assert_eq!(run("標|題", "heading2"), "## 標|題");
        assert_eq!(run("## 標|題", "heading2"), "標|題");
        assert_eq!(run("## 標|題", "heading1"), "# 標|題");
        assert_eq!(run("# 標|題", "bullet"), "- 標|題");
        assert_eq!(run("- 標|題", "task"), "- [ ] 標|題");
        assert_eq!(run("- [x] 標|題", "task"), "標|題");
        assert_eq!(run("- 標|題", "heading1"), "# 標|題");
        assert_eq!(run("|a\n\nb|", "ordered"), "|1. a\n\n2. b|");
        assert_eq!(run("|", "bullet"), "- |");
        assert_eq!(run("引|", "quote"), "> 引|");
        assert_eq!(run("> 引|", "quote"), "引|");
    }

    #[test]
    fn callouts_and_code_wrap_whole_blocks() {
        assert_eq!(run("引|", "callout"), "> [!TIP]\n> 引|");
        assert_eq!(run("> 一|\n> 二", "callout"), "> [!TIP]\n> 一\n> 二|");
        assert_eq!(
            run("> [!TIP]\n> 一|\n> 二\n\n尾", "callout"),
            "一\n二|\n\n尾"
        );
        assert_eq!(run("> [!TIP]\n> 一|", "quote"), "> 一|");
        assert_eq!(run("首\n\n|一|", "callout"), "首\n\n|> [!TIP]\n> 一|");
        assert_eq!(run("|", "codeBlock"), "```\n|\n```");
        assert_eq!(run("let| a", "codeBlock"), "```\nlet| a\n```");
        assert_eq!(run("|a\n\nb|", "heading2"), "|## a\n\n## b|");
    }

    #[test]
    fn links_place_the_caret_where_typing_continues() {
        assert_eq!(run("|字|", "link"), "[字](|)");
        assert_eq!(run("|", "link"), "[|]()");
        assert_eq!(run("|https://a.tw|", "link"), "[|](https://a.tw)");
        assert_eq!(
            link_at("見 [站](https://a.tw)", 3).as_deref(),
            Some("https://a.tw")
        );
        assert_eq!(link_at("[[筆記|別名]]", 6).as_deref(), Some("筆記"));
        assert_eq!(link_at("沒有", 1), None);
    }

    #[test]
    fn return_continues_and_leaves_lists() {
        assert_eq!(run("段落|", "return"), "段落\n\n|");
        assert_eq!(run("- 一|", "return"), "- 一\n- |");
        assert_eq!(run("- [x] 一|", "return"), "- [x] 一\n- [ ] |");
        assert_eq!(run("- 一\n- |", "return"), "- 一\n\n|");
        assert_eq!(
            run("1. 一|\n2. 二\n3. 三", "return"),
            "1. 一\n2. |\n3. 二\n4. 三"
        );
        assert_eq!(run("```\ncode|\n```", "return"), "default");
    }

    #[test]
    fn delete_removes_hidden_markers_as_a_whole() {
        assert_eq!(run("## |標題", "delete"), "|標題");
        assert_eq!(run("- [ ] |", "delete"), "|");
        assert_eq!(run("> |引", "delete"), "|引");
        assert_eq!(run("上\n\n|下", "delete"), "上|下");
        assert_eq!(run("上|下", "delete"), "default");
    }

    #[test]
    fn list_items_shift_and_tasks_toggle() {
        assert_eq!(run("- 一\n- 二|", "indent"), "- 一\n  - 二|");
        assert_eq!(run("- 一\n  - 二|", "outdent"), "- 一\n- 二|");
        assert_eq!(run("段落|", "indent"), "default");
        assert_eq!(
            run("- [ ] 一\n- [ ] 二|", "toggleTask"),
            "- [ ] 一\n- [x] 二|"
        );
    }

    #[test]
    fn slashes_and_brackets_ask_for_a_list() {
        let found = |before| trigger(before).map(|t| (t.link, t.start, t.query));
        assert_eq!(found("/ta"), Some((false, 0, "ta".into())));
        assert_eq!(found("🐈 /"), Some((false, 3, String::new())));
        assert_eq!(found("見 [[讀書"), Some((true, 2, "讀書".into())));
        for text in ["", "1/2", "/a b", "[[讀書]] ", "`/", "見 [[#節"] {
            assert_eq!(found(text), None, "{text}");
        }
    }
}
