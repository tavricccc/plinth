//! Typst 的规则：正文、代码和公式三种写法互相嵌套。
//!
//! 正文是默认的写法；`#` 之后是代码，代码里的 `[…]` 又是正文，`$…$` 是公式。跨行时把外层的括号记在
//! [`LineState::Typst`] 的栈里。只按单行判断，不建立语法树：跨行的 `*强调*` 不识别，超过
//! [`MAX_DEPTH`] 层的括号不再记录，只影响颜色。

use super::{Lexer, LineState, TokenKind, expand, language_at, scan, starts_with};
use crate::lang::fence_language;

/// 栈里最多记录的括号层数，每层两位。
const MAX_DEPTH: u32 = 8;

/// 栈里的一层：代码块、代码里的圆括号、代码里的正文。
const BLOCK: u16 = 1;
const PAREN: u16 = 2;
const CONTENT: u16 = 3;

/// [`LineState::Typst`] 的 `inside`：不在字符串、公式、原文或注释里。
const NOTHING: u8 = 0;
const STRING: u8 = 1;
const MATH: u8 = 2;
/// 没有写明语言、或位于括号里的原文（三个以上反引号）。
const RAW: u8 = 3;
/// 块注释；大于它的部分是嵌套层数。
const COMMENT: u8 = 0x10;

/// 语句开头的关键字：之后直到行尾都是代码。
const STATEMENTS: &[&str] = &[
    "let", "set", "show", "import", "include", "if", "else", "for", "while", "return", "context",
];
const KEYWORDS: &[&str] = &["in", "and", "or", "not", "as", "break", "continue"];
const CONSTANTS: &[&str] = &["none", "auto", "true", "false"];

/// 括号的栈，最里面一层在最低的两位。
#[derive(Clone, Copy)]
struct Stack(u16);

impl Stack {
    fn top(self) -> u16 {
        self.0 & 3
    }

    fn depth(self) -> u32 {
        (16 - self.0.leading_zeros()).div_ceil(2)
    }

    fn push(&mut self, kind: u16) {
        if self.depth() < MAX_DEPTH {
            self.0 = self.0 << 2 | kind;
        }
    }

    fn pop(&mut self, kind: u16) -> bool {
        let found = self.top() == kind;
        if found {
            self.0 >>= 2;
        }
        found
    }
}

fn state(stack: Stack, inside: u8) -> LineState {
    match (stack.0, inside) {
        (0, NOTHING) => LineState::Normal,
        (stack, inside) => LineState::Typst { stack, inside },
    }
}

fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

/// 不用空格分词的文字：汉字、假名和谚文。
fn is_east_asian(c: char) -> bool {
    matches!(c as u32, 0x1100..=0x11FF | 0x2E80..=0x9FFF | 0xAC00..=0xD7FF | 0xF900..=0xFAFF
        | 0x20000..=0x3FFFF)
}

impl Lexer<'_> {
    /// 分析 Typst 的一行，返回下一行开头的状态。
    pub(super) fn typst_line(&mut self, from: LineState) -> LineState {
        let chars = self.chars;
        let n = chars.len();
        if let LineState::Fence {
            language, inner, ..
        } = from
        {
            return self.typst_raw(language, inner);
        }
        let (mut stack, inside) = match from {
            LineState::Typst { stack, inside } => (Stack(stack), inside),
            _ => (Stack(0), NOTHING),
        };
        let mut i = match inside {
            NOTHING => 0,
            _ => match self.typst_close(0, 0, inside) {
                Ok(end) => end,
                Err(inside) => return state(stack, inside),
            },
        };
        // 代码语句（`#let …`）所在的层数：直到行尾或 `;` 都是代码。
        let mut statement: Option<u32> = None;
        if i == 0 && matches!(stack.top(), 0 | CONTENT) {
            match self.typst_line_start() {
                Ok(end) => i = end,
                Err(end) => {
                    self.push(scan(chars, 0, char::is_whitespace), end, TokenKind::Heading);
                    i = end;
                }
            }
        }
        while i < n {
            let c = chars[i];
            if starts_with(chars, i, "//") && !(i > 0 && chars[i - 1] == ':') {
                self.push(i, n, TokenKind::Comment);
                break;
            }
            if starts_with(chars, i, "/*") {
                match self.typst_close(i, i + 2, COMMENT + 1) {
                    Ok(end) => i = end,
                    Err(inside) => return state(stack, inside),
                }
                continue;
            }
            if c == '`' {
                match self.typst_ticks(i, stack) {
                    Ok(end) => i = end,
                    Err(next) => return next,
                }
                continue;
            }
            if c == '$' {
                match self.typst_close(i, i + 1, MATH) {
                    Ok(end) => i = end,
                    Err(inside) => return state(stack, inside),
                }
                continue;
            }
            let code = matches!(stack.top(), BLOCK | PAREN) || statement == Some(stack.depth());
            if code {
                match c {
                    '"' => match self.typst_close(i, i + 1, STRING) {
                        Ok(end) => i = end,
                        Err(inside) => return state(stack, inside),
                    },
                    '{' | '(' | '[' => {
                        stack.push(match c {
                            '{' => BLOCK,
                            '(' => PAREN,
                            _ => CONTENT,
                        });
                        i += 1;
                    }
                    '}' | ')' | ']' => {
                        // 语句外面的括号收尾时，语句也结束。
                        let kind = match c {
                            '}' => BLOCK,
                            ')' => PAREN,
                            _ => CONTENT,
                        };
                        if stack.pop(kind) && statement.is_some_and(|depth| stack.depth() < depth) {
                            statement = None;
                        }
                        i += 1;
                        if statement.is_none() {
                            i = self.typst_chain(i, &mut stack);
                        }
                    }
                    ';' => {
                        statement = statement.filter(|depth| *depth != stack.depth());
                        i += 1;
                    }
                    _ => i = self.typst_code(i, stack.top() == PAREN),
                }
                continue;
            }
            match c {
                '#' => {
                    let end = scan(chars, i + 1, word);
                    let name: String = chars[i + 1..end].iter().collect();
                    if STATEMENTS.contains(&name.as_str()) {
                        self.push(i, end, TokenKind::Keyword);
                        statement = Some(stack.depth());
                        i = end;
                    } else if end > i + 1 {
                        let kind = match chars.get(end) {
                            _ if CONSTANTS.contains(&name.as_str()) => TokenKind::Builtin,
                            _ if KEYWORDS.contains(&name.as_str()) => TokenKind::Keyword,
                            _ if chars[i + 1].is_ascii_digit() => TokenKind::Number,
                            Some('(' | '[') => TokenKind::Function,
                            _ => TokenKind::Variable,
                        };
                        self.push(i, end, kind);
                        i = self.typst_chain(end, &mut stack);
                    } else {
                        self.push(i, i + 1, TokenKind::Keyword);
                        i += 1;
                        match chars.get(i) {
                            Some('{') => stack.push(BLOCK),
                            Some('(') => stack.push(PAREN),
                            Some('[') => stack.push(CONTENT),
                            Some('"') => {
                                match self.typst_close(i, i + 1, STRING) {
                                    Ok(end) => i = end,
                                    Err(inside) => return state(stack, inside),
                                }
                                continue;
                            }
                            _ => continue,
                        }
                        i += 1;
                    }
                }
                ']' if stack.pop(CONTENT) => {
                    i += 1;
                    if statement.is_some_and(|depth| stack.depth() < depth) {
                        statement = None;
                    }
                    if statement != Some(stack.depth()) && matches!(stack.top(), 0 | CONTENT) {
                        i = self.typst_chain(i, &mut stack);
                    }
                }
                _ => i = self.typst_markup(i),
            }
        }
        state(stack, NOTHING)
    }

    /// 行首的正文结构：返回列表标记之后的位置；是标题时以 `Err` 返回标题结束的位置。
    fn typst_line_start(&mut self) -> Result<usize, usize> {
        let chars = self.chars;
        let i = scan(chars, 0, char::is_whitespace);
        let blank = |at: usize| chars.get(at).is_none_or(|c| c.is_whitespace());
        let marks = scan(chars, i, |c| c == '=');
        if marks > i && blank(marks) {
            // 标题里的标签、代码和公式照常着色。
            let stop = (marks..chars.len())
                .find(|&k| {
                    matches!(chars[k], '#' | '$' | '`' | '<' | ']') && chars[k - 1] != '\\'
                        || starts_with(chars, k, "//")
                        || starts_with(chars, k, "/*")
                })
                .unwrap_or(chars.len());
            return Err(stop);
        }
        let end = match chars.get(i) {
            Some('-' | '+') => i + 1,
            // `/ 名词: 说明`
            Some('/') if chars[i..].contains(&':') => i + 1,
            Some(c) if c.is_ascii_digit() => {
                let end = scan(chars, i, |c| c.is_ascii_digit());
                if chars.get(end) != Some(&'.') {
                    return Ok(i);
                }
                end + 1
            }
            _ => return Ok(i),
        };
        if !blank(end) {
            return Ok(i);
        }
        self.push(i, end, TokenKind::Keyword);
        Ok(end)
    }

    /// 正文里 `i` 处的结构，返回其后的位置。
    fn typst_markup(&mut self, i: usize) -> usize {
        let chars = self.chars;
        match chars[i] {
            '\\' => {
                let end = if starts_with(chars, i, "\\u{") {
                    scan(chars, i, |c| c != '}') + 1
                } else {
                    i + 2
                }
                .min(chars.len());
                if chars.get(i + 1).is_some_and(|c| !c.is_whitespace()) {
                    self.push(i, end, TokenKind::Escape);
                }
                end
            }
            mark @ ('*' | '_') => {
                let inner =
                    |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric() && !is_east_asian(*c));
                // 单词中间的 `*`、`_` 是普通文字；中日韩文字不算单词，与 Typst 一致。
                if i > 0 && inner(chars.get(i - 1)) && inner(chars.get(i + 1)) {
                    return i + 1;
                }
                let kind = if mark == '*' {
                    TokenKind::Strong
                } else {
                    TokenKind::Emphasis
                };
                // 里面还有别的结构时只给标记着色，结构各自着色。
                let close = (i + 1..chars.len()).find(|&k| {
                    matches!(
                        chars[k],
                        '*' | '_' | '#' | '$' | '`' | '\\' | '[' | ']' | '@'
                    )
                });
                match close.filter(|&k| chars[k] == mark && k > i + 1) {
                    Some(close) => {
                        self.push(i, close + 1, kind);
                        close + 1
                    }
                    None => {
                        self.push(i, i + 1, kind);
                        i + 1
                    }
                }
            }
            '@' => {
                let end = scan(chars, i + 1, |c| word(c) || matches!(c, ':' | '.'));
                let end = end - usize::from(end > i + 1 && matches!(chars[end - 1], ':' | '.'));
                if end > i + 1 {
                    self.push(i, end, TokenKind::Link);
                }
                end.max(i + 1)
            }
            '<' => {
                let end = scan(chars, i + 1, |c| word(c) || matches!(c, ':' | '.'));
                if end > i + 1 && chars.get(end) == Some(&'>') {
                    self.push(i, end + 1, TokenKind::Link);
                    return end + 1;
                }
                i + 1
            }
            'h' => self.bare_url(i).unwrap_or(i + 1),
            _ => i + 1,
        }
    }

    /// 代码里 `i` 处的单词、数字或符号，返回其后的位置；`arguments` 表示在圆括号里，`名字:` 是参数名。
    fn typst_code(&mut self, i: usize, arguments: bool) -> usize {
        let chars = self.chars;
        let c = chars[i];
        if c.is_ascii_digit() {
            let end = scan(chars, i, |c| c.is_alphanumeric() || matches!(c, '.' | '%'));
            self.push(i, end, TokenKind::Number);
            return end;
        }
        if c == '<' {
            return self.typst_markup(i);
        }
        if !(c.is_alphabetic() || c == '_') {
            return i + 1;
        }
        let end = scan(chars, i, word);
        let name: String = chars[i..end].iter().collect();
        let name = name.as_str();
        let after = scan(chars, end, char::is_whitespace);
        let kind = if i > 0 && chars[i - 1] == '.' && chars.get(end) != Some(&'(') {
            return end;
        } else if STATEMENTS.contains(&name) || KEYWORDS.contains(&name) {
            TokenKind::Keyword
        } else if arguments && chars.get(after) == Some(&':') {
            TokenKind::Property
        } else if CONSTANTS.contains(&name) {
            TokenKind::Builtin
        } else if matches!(chars.get(end), Some('(' | '[')) {
            TokenKind::Function
        } else {
            return end;
        };
        self.push(i, end, kind);
        end
    }

    /// `#名字` 或括号之后紧接着的部分：`.方法`、`(参数)`、`[正文]`；打开的括号入栈。
    fn typst_chain(&mut self, mut i: usize, stack: &mut Stack) -> usize {
        let chars = self.chars;
        while chars.get(i) == Some(&'.') && chars.get(i + 1).is_some_and(|c| c.is_alphabetic()) {
            let end = scan(chars, i + 1, word);
            if matches!(chars.get(end), Some('(' | '[')) {
                self.push(i + 1, end, TokenKind::Function);
            }
            i = end;
        }
        match chars.get(i) {
            Some('(') => stack.push(PAREN),
            Some('[') => stack.push(CONTENT),
            _ => return i,
        }
        i + 1
    }

    /// 从 `from` 起找 `inside` 的收尾，把 `start` 到收尾着色并返回其后的位置；到行尾还没有收尾时
    /// 返回带到下一行的 `inside`。
    fn typst_close(&mut self, start: usize, from: usize, inside: u8) -> Result<usize, u8> {
        let chars = self.chars;
        let n = chars.len();
        let mut i = from;
        let (mut inside, kind) = match inside {
            STRING | MATH | RAW => (inside, TokenKind::String),
            _ => (inside, TokenKind::Comment),
        };
        while i < n {
            match inside {
                STRING | MATH if chars[i] == '\\' => i += 2,
                STRING if chars[i] == '"' => {
                    self.push(start, i + 1, kind);
                    return Ok(i + 1);
                }
                MATH if chars[i] == '$' => {
                    self.push(start, i + 1, kind);
                    return Ok(i + 1);
                }
                RAW if starts_with(chars, i, "```") => {
                    let end = scan(chars, i, |c| c == '`');
                    self.push(start, end, kind);
                    return Ok(end);
                }
                STRING | MATH | RAW => i += 1,
                _ if starts_with(chars, i, "/*") => {
                    inside = inside.saturating_add(1);
                    i += 2;
                }
                _ if starts_with(chars, i, "*/") => {
                    inside -= 1;
                    i += 2;
                    if inside == COMMENT {
                        self.push(start, i, kind);
                        return Ok(i);
                    }
                }
                _ => i += 1,
            }
        }
        self.push(start, n, kind);
        Err(inside)
    }

    /// `i` 处反引号开始的原文，返回其后的位置；跨行时返回下一行开头的状态。
    fn typst_ticks(&mut self, i: usize, stack: Stack) -> Result<usize, LineState> {
        let chars = self.chars;
        let open = scan(chars, i, |c| c == '`');
        match open - i {
            // 空的原文。
            2 => {
                self.push(i, open, TokenKind::String);
                Ok(open)
            }
            1 => {
                let end = scan(chars, open, |c| c != '`');
                let end = (end + 1).min(chars.len());
                self.push(i, end, TokenKind::String);
                Ok(end)
            }
            _ => match self.typst_close(i, open, RAW) {
                Ok(end) => Ok(end),
                Err(inside) => {
                    let info: String = chars[open..].iter().collect();
                    match fence_language(&info) {
                        // 没有地方同时记下括号和语言：括号里的原文不按语言着色。
                        Some(language) if stack.0 == 0 => Err(LineState::Fence {
                            tilde: false,
                            language,
                            inner: 0,
                        }),
                        _ => Err(state(stack, inside)),
                    }
                }
            },
        }
    }

    /// 写明语言的原文里的一行。
    fn typst_raw(&mut self, language: u8, inner: u8) -> LineState {
        let chars = self.chars;
        let from = LineState::Fence {
            tilde: false,
            language,
            inner,
        };
        let indent = scan(chars, 0, char::is_whitespace);
        if starts_with(chars, indent, "```") {
            self.push(indent, chars.len(), TokenKind::String);
            return LineState::Normal;
        }
        let Some(code) = language_at(language) else {
            return from;
        };
        let next =
            Lexer::new(code, chars, self.tokens.as_deref_mut(), self.base).run(expand(inner));
        LineState::Fence {
            tilde: false,
            language,
            inner: super::compact(next),
        }
    }
}
