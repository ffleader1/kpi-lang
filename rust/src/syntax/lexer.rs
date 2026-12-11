//! Bộ tách từ — tương ứng `syntax/lexer.go`.
//!
//! Giống Go: dấu `;` được tự chèn ở cuối dòng nếu từ tố cuối dòng là tên, số, phần trăm, chuỗi,
//! true/false, `)`, `]` hoặc `}`.

use super::token::{keyword, Kind, Pos, Token};
use crate::gofmt::{is_letter as uni_letter, is_unicode_digit, quote_rune};
use std::fmt;

/// Một lỗi cú pháp kèm mã lỗi (SYN01 từ vựng, SYN02 cú pháp).
#[derive(Clone, Debug, PartialEq)]
pub struct Error {
    pub code: &'static str,
    pub pos: Pos,
    pub msg: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: [{}] {}", self.pos, self.code, self.msg)
    }
}

impl std::error::Error for Error {}

/// Ký tự đọc được: `None` = hết tệp. Byte không phải UTF-8 đọc thành U+FFFD rộng 1 byte
/// (như `utf8.DecodeRune` của Go).
type R = Option<char>;

const RUNE_ERROR: char = '\u{FFFD}';

fn decode(src: &[u8]) -> (R, usize) {
    if src.is_empty() {
        return (None, 0);
    }
    let b = src[0];
    if b < 0x80 {
        return (Some(b as char), 1);
    }
    let n = if b & 0xE0 == 0xC0 {
        2
    } else if b & 0xF0 == 0xE0 {
        3
    } else if b & 0xF8 == 0xF0 {
        4
    } else {
        return (Some(RUNE_ERROR), 1);
    };
    if src.len() < n {
        return (Some(RUNE_ERROR), 1);
    }
    match std::str::from_utf8(&src[..n]) {
        Ok(s) => (s.chars().next(), n),
        Err(_) => (Some(RUNE_ERROR), 1),
    }
}

fn is_letter(r: R) -> bool {
    matches!(r, Some(c) if c == '_' || uni_letter(c))
}

fn is_digit(r: R) -> bool {
    matches!(r, Some(c) if c.is_ascii_digit())
}

/// Bộ tách từ.
#[derive(Clone)]
pub struct Lexer<'a> {
    file: String,
    src: &'a [u8],
    off: usize,
    line: usize,
    col: usize,
    semi: bool,
    pub errors: Vec<Error>,
}

impl<'a> Lexer<'a> {
    pub fn new(file: &str, src: &'a [u8]) -> Lexer<'a> {
        let src = if src.len() >= 3 && src[0] == 0xEF && src[1] == 0xBB && src[2] == 0xBF { &src[3..] } else { src };
        Lexer { file: file.to_string(), src, off: 0, line: 1, col: 1, semi: false, errors: Vec::new() }
    }

    fn pos(&self) -> Pos {
        Pos { file: self.file.clone(), line: self.line, col: self.col }
    }

    fn error(&mut self, p: Pos, msg: String) {
        self.errors.push(Error { code: "SYN01", pos: p, msg });
    }

    fn peek(&self) -> (R, usize) {
        decode(&self.src[self.off.min(self.src.len())..])
    }

    fn peek_at(&self, k: usize) -> R {
        let mut off = self.off;
        for _ in 0..k {
            if off >= self.src.len() {
                return None;
            }
            let (_, w) = decode(&self.src[off..]);
            off += w;
        }
        if off >= self.src.len() {
            return None;
        }
        decode(&self.src[off..]).0
    }

    fn next_rune(&mut self) -> R {
        let (r, w) = self.peek();
        let bad = r == Some(RUNE_ERROR) && w == 1;
        if bad {
            self.error(self.pos(), "tệp không phải UTF-8 hợp lệ (byte lạ ở đây)".into());
        }
        if w == 0 {
            return None;
        }
        if bad {
            self.error(self.pos(), "byte không phải UTF-8 hợp lệ".into());
        }
        self.off += w;
        if r == Some('\n') {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        r
    }

    fn tok(kind: Kind, lit: &str, pos: Pos) -> Token {
        Token { kind, lit: lit.to_string(), pos, auto: false, end: Pos::default() }
    }

    fn auto_semi(lit: &str, p: Pos) -> Token {
        Token { kind: Kind::Semi, lit: lit.to_string(), pos: p.clone(), auto: true, end: p }
    }

    /// Trả từ tố kế tiếp.
    pub fn next_token(&mut self) -> Token {
        loop {
            let (r, _) = self.peek();
            match r {
                Some('\n') => {
                    let p = self.pos();
                    self.next_rune();
                    if self.semi {
                        self.semi = false;
                        return Self::auto_semi("\n", p);
                    }
                    continue;
                }
                Some(' ') | Some('\t') | Some('\r') => {
                    self.next_rune();
                    continue;
                }
                Some('/') if self.peek_at(1) == Some('/') => {
                    loop {
                        let (c, _) = self.peek();
                        if c == Some('\n') || c.is_none() {
                            break;
                        }
                        self.next_rune();
                    }
                    continue;
                }
                Some('/') if self.peek_at(1) == Some('*') => {
                    let p = self.pos();
                    self.next_rune();
                    self.next_rune();
                    let mut had_nl = false;
                    let mut closed = false;
                    loop {
                        let c = self.next_rune();
                        if c.is_none() {
                            break;
                        }
                        if c == Some('\n') {
                            had_nl = true;
                        }
                        if c == Some('*') && self.peek().0 == Some('/') {
                            self.next_rune();
                            closed = true;
                            break;
                        }
                    }
                    if !closed {
                        self.error(p.clone(), "chú thích /* chưa được đóng bằng */".into());
                    }
                    if had_nl && self.semi {
                        self.semi = false;
                        return Self::auto_semi("\n", p);
                    }
                    continue;
                }
                _ => {}
            }
            break;
        }
        let p = self.pos();
        let (r, _) = self.peek();
        let r = match r {
            None => {
                if self.semi {
                    self.semi = false;
                    return Self::auto_semi("", p);
                }
                return Token { kind: Kind::Eof, lit: String::new(), pos: p.clone(), auto: false, end: p };
            }
            Some(c) => c,
        };
        let mut tok = self.scan(p, r);
        tok.end = self.pos();
        self.semi = matches!(
            tok.kind,
            Kind::Ident | Kind::Number | Kind::Percent | Kind::String | Kind::True | Kind::False | Kind::Rparen | Kind::Rbrack | Kind::Rbrace
        );
        tok
    }

    fn scan(&mut self, p: Pos, r: char) -> Token {
        if is_letter(Some(r)) {
            let mut b = String::new();
            loop {
                let (c, _) = self.peek();
                let ok = match c {
                    Some(ch) => is_letter(c) || is_unicode_digit(ch),
                    None => false,
                };
                if !ok {
                    break;
                }
                if let Some(ch) = self.next_rune() {
                    b.push(ch);
                }
            }
            if let Some(k) = keyword(&b) {
                return Self::tok(k, &b, p);
            }
            return Token { kind: Kind::Ident, lit: b, pos: p, auto: false, end: Pos::default() };
        }
        if r.is_ascii_digit() || (r == '.' && is_digit(self.peek_at(1))) {
            return self.number(p);
        }
        if r == '"' {
            return self.string(p);
        }
        self.next_rune();
        let two = |lx: &mut Self, next: char, k2: Kind, k1: Kind, p: Pos| -> Token {
            if lx.peek().0 == Some(next) {
                lx.next_rune();
                return Self::tok(k2, k2.as_str(), p);
            }
            Self::tok(k1, k1.as_str(), p)
        };
        match r {
            '+' => Self::tok(Kind::Add, "+", p),
            '-' => Self::tok(Kind::Sub, "-", p),
            '*' => Self::tok(Kind::Mul, "*", p),
            '/' => Self::tok(Kind::Quo, "/", p),
            '^' => Self::tok(Kind::Caret, "^", p),
            '!' => two(self, '=', Kind::Neq, Kind::Not, p),
            '=' => two(self, '=', Kind::Eql, Kind::Assign, p),
            '<' => two(self, '=', Kind::Leq, Kind::Lss, p),
            '>' => two(self, '=', Kind::Geq, Kind::Gtr, p),
            '&' => {
                if self.peek().0 == Some('&') {
                    self.next_rune();
                    return Self::tok(Kind::Land, "&&", p);
                }
                self.error(p.clone(), "'&' đơn lẻ: phép VÀ viết là '&&'".into());
                Self::tok(Kind::Land, "&&", p)
            }
            '|' => {
                if self.peek().0 == Some('|') {
                    self.next_rune();
                    return Self::tok(Kind::Lor, "||", p);
                }
                self.error(p.clone(), "'|' đơn lẻ: phép HOẶC viết là '||'".into());
                Self::tok(Kind::Lor, "||", p)
            }
            ':' => Self::tok(Kind::Colon, ":", p),
            ',' => Self::tok(Kind::Comma, ",", p),
            ';' => Self::tok(Kind::Semi, ";", p),
            '.' => two(self, '.', Kind::Range, Kind::Dot, p),
            '(' => Self::tok(Kind::Lparen, "(", p),
            ')' => Self::tok(Kind::Rparen, ")", p),
            '[' => Self::tok(Kind::Lbrack, "[", p),
            ']' => Self::tok(Kind::Rbrack, "]", p),
            '{' => Self::tok(Kind::Lbrace, "{", p),
            '}' => Self::tok(Kind::Rbrace, "}", p),
            '%' => {
                self.error(p.clone(), "dấu % phải đứng ngay sau một con số, vd 30%".into());
                Self::tok(Kind::Illegal, "%", p)
            }
            '×' => {
                self.error(p.clone(), "dùng '*' cho phép nhân (không dùng '×')".into());
                Self::tok(Kind::Mul, "*", p)
            }
            '÷' => {
                self.error(p.clone(), "dùng '/' cho phép chia (không dùng '÷')".into());
                Self::tok(Kind::Quo, "/", p)
            }
            '“' | '”' | '‘' | '’' => {
                self.error(p.clone(), format!("dấu nháy cong {}: chuỗi phải dùng dấu nháy thẳng \"", quote_rune(r)));
                if r == '“' {
                    let mut b = String::new();
                    loop {
                        let (c, _) = self.peek();
                        if c.is_none() || c == Some('\n') {
                            break;
                        }
                        self.next_rune();
                        if c == Some('”') || c == Some('"') {
                            break;
                        }
                        if let Some(ch) = c {
                            b.push(ch);
                        }
                    }
                    return Token { kind: Kind::String, lit: b, pos: p, auto: false, end: Pos::default() };
                }
                Self::tok(Kind::Illegal, &r.to_string(), p)
            }
            _ => {
                self.error(p.clone(), format!("ký tự không hợp lệ {}", quote_rune(r)));
                Self::tok(Kind::Illegal, &r.to_string(), p)
            }
        }
    }

    fn digits(&mut self, b: &mut String) {
        let mut last: R = None;
        loop {
            let (c, _) = self.peek();
            if c == Some('_') {
                if !is_digit(last) || !is_digit(self.peek_at(1)) {
                    self.error(self.pos(), "dấu '_' trong số chỉ được đứng giữa hai chữ số".into());
                }
                self.next_rune();
                last = c;
                continue;
            }
            if !is_digit(c) {
                return;
            }
            if let Some(ch) = self.next_rune() {
                b.push(ch);
            }
            last = c;
        }
    }

    fn number(&mut self, p: Pos) -> Token {
        let mut b = String::new();
        self.digits(&mut b);
        if self.peek().0 == Some('.') && is_digit(self.peek_at(1)) {
            if let Some(ch) = self.next_rune() {
                b.push(ch);
            }
            self.digits(&mut b);
        }
        let c = self.peek().0;
        if c == Some('e') || c == Some('E') {
            let n = self.peek_at(1);
            if is_digit(n) || ((n == Some('+') || n == Some('-')) && is_digit(self.peek_at(2))) {
                if let Some(ch) = self.next_rune() {
                    b.push(ch);
                }
                if n == Some('+') || n == Some('-') {
                    if let Some(ch) = self.next_rune() {
                        b.push(ch);
                    }
                }
                self.digits(&mut b);
            }
        }
        if self.peek().0 == Some('%') {
            self.next_rune();
            return Token { kind: Kind::Percent, lit: b, pos: p, auto: false, end: Pos::default() };
        }
        let c = self.peek().0;
        if is_letter(c) || is_digit(c) {
            if (c == Some('e') || c == Some('E')) && !is_letter(self.peek_at(1)) {
                self.error(self.pos(), "số mũ viết thiếu: sau 'e' cần chữ số (vd 1e9, 2.5e-3)".into());
            } else {
                self.error(self.pos(), "cần dấu cách giữa con số và đơn vị (vd: 5 km, không viết 5km)".into());
            }
        }
        Token { kind: Kind::Number, lit: b, pos: p, auto: false, end: Pos::default() }
    }

    fn string(&mut self, p: Pos) -> Token {
        self.next_rune(); // "
        let mut b = String::new();
        loop {
            let (c, _) = self.peek();
            match c {
                None | Some('\n') => {
                    self.error(p.clone(), "chuỗi chưa được đóng bằng dấu \"".into());
                    return Token { kind: Kind::String, lit: b, pos: p, auto: false, end: Pos::default() };
                }
                Some('"') => {
                    self.next_rune();
                    return Token { kind: Kind::String, lit: b, pos: p, auto: false, end: Pos::default() };
                }
                Some('\\') => {
                    let ep = self.pos();
                    self.next_rune();
                    let e = self.next_rune();
                    match e {
                        Some('n') => b.push('\n'),
                        Some('t') => b.push('\t'),
                        Some('\\') => b.push('\\'),
                        Some('"') => b.push('"'),
                        _ => {
                            let shown = e.unwrap_or(RUNE_ERROR);
                            self.error(ep, format!("chuỗi thoát không hợp lệ '\\{}' (chỉ có \\n \\t \\\\ \\\")", shown));
                        }
                    }
                }
                Some(ch) => {
                    if (ch as u32) < 0x20 && ch != '\t' {
                        self.error(
                            self.pos(),
                            format!("ký tự điều khiển (mã {}) không được nằm trong chuỗi; xuống dòng viết \\n", ch as u32),
                        );
                    }
                    if let Some(x) = self.next_rune() {
                        b.push(x);
                    }
                }
            }
        }
    }
}

/// Trả toàn bộ từ tố (dùng cho test và công cụ).
pub fn tokenize(file: &str, src: &[u8]) -> (Vec<Token>, Vec<Error>) {
    let mut l = Lexer::new(file, src);
    let mut out = Vec::new();
    loop {
        let t = l.next_token();
        let eof = t.kind == Kind::Eof;
        out.push(t);
        if eof {
            break;
        }
    }
    (out, l.errors)
}
