//! Từ tố (token) và vị trí — tương ứng `syntax/token.go`.

use serde::Serialize;
use std::fmt;

/// Vị trí trong tệp nguồn; `line` và `col` bắt đầu từ 1, `col` đếm theo ký tự Unicode.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize)]
pub struct Pos {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
    pub line: usize,
    pub col: usize,
}

impl Pos {
    pub fn new(file: &str, line: usize, col: usize) -> Pos {
        Pos { file: file.to_string(), line, col }
    }
    /// Vị trí chỉ có tên tệp (dòng 0).
    pub fn file_only(file: &str) -> Pos {
        Pos { file: file.to_string(), line: 0, col: 0 }
    }
    /// Vị trí có thật không.
    pub fn is_valid(&self) -> bool {
        self.line > 0
    }
}

impl fmt::Display for Pos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.file.is_empty() {
            write!(f, "{}:{}", self.line, self.col)
        } else {
            write!(f, "{}:{}:{}", self.file, self.line, self.col)
        }
    }
}

/// Loại từ tố.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Illegal,
    Eof,
    Ident,
    Number,
    Percent,
    String,
    Add,
    Sub,
    Mul,
    Quo,
    Not,
    Land,
    Lor,
    Eql,
    Neq,
    Lss,
    Leq,
    Gtr,
    Geq,
    Assign,
    Colon,
    Comma,
    Semi,
    Dot,
    Range,
    Caret,
    Lparen,
    Rparen,
    Lbrack,
    Rbrack,
    Lbrace,
    Rbrace,
    Package,
    Import,
    Unit,
    Param,
    Measure,
    Kpi,
    Scale,
    Grading,
    Org,
    Template,
    Part,
    Use,
    Policy,
    Doc,
    Subject,
    For,
    In,
    True,
    False,
}

impl Kind {
    /// Tên hiển thị (giống `kindNames` của bản Go).
    pub fn as_str(self) -> &'static str {
        use Kind::*;
        match self {
            Illegal => "ký tự lạ",
            Eof => "hết tệp",
            Ident => "tên",
            Number => "số",
            Percent => "phần trăm",
            String => "chuỗi",
            Add => "+",
            Sub => "-",
            Mul => "*",
            Quo => "/",
            Not => "!",
            Land => "&&",
            Lor => "||",
            Eql => "==",
            Neq => "!=",
            Lss => "<",
            Leq => "<=",
            Gtr => ">",
            Geq => ">=",
            Assign => "=",
            Colon => ":",
            Comma => ",",
            Semi => ";",
            Dot => ".",
            Range => "..",
            Caret => "^",
            Lparen => "(",
            Rparen => ")",
            Lbrack => "[",
            Rbrack => "]",
            Lbrace => "{",
            Rbrace => "}",
            Package => "package",
            Import => "import",
            Unit => "unit",
            Param => "param",
            Measure => "measure",
            Kpi => "kpi",
            Scale => "scale",
            Grading => "grading",
            Org => "org",
            Template => "template",
            Part => "part",
            Use => "use",
            Policy => "policy",
            Doc => "doc",
            Subject => "subject",
            For => "for",
            In => "in",
            True => "true",
            False => "false",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Từ khóa cứng (không bao giờ dùng làm tên).
pub fn keyword(s: &str) -> Option<Kind> {
    Some(match s {
        "package" => Kind::Package,
        "import" => Kind::Import,
        "for" => Kind::For,
        "in" => Kind::In,
        "true" => Kind::True,
        "false" => Kind::False,
        _ => return None,
    })
}

/// Từ khóa mềm: chỉ là từ khóa khi đứng đầu một khai báo.
pub fn soft_keyword(s: &str) -> Option<Kind> {
    Some(match s {
        "unit" => Kind::Unit,
        "param" => Kind::Param,
        "measure" => Kind::Measure,
        "kpi" => Kind::Kpi,
        "scale" => Kind::Scale,
        "grading" => Kind::Grading,
        "org" => Kind::Org,
        "template" => Kind::Template,
        "part" => Kind::Part,
        "use" => Kind::Use,
        "policy" => Kind::Policy,
        "doc" => Kind::Doc,
        "subject" => Kind::Subject,
        _ => return None,
    })
}

/// Một từ tố.
#[derive(Clone, Debug)]
pub struct Token {
    pub kind: Kind,
    /// nội dung gốc (tên, số, chuỗi đã giải mã)
    pub lit: String,
    pub pos: Pos,
    /// dấu ; được tự chèn do xuống dòng
    pub auto: bool,
    /// vị trí ngay sau từ tố
    pub end: Pos,
}

impl Default for Token {
    fn default() -> Self {
        Token { kind: Kind::Illegal, lit: String::new(), pos: Pos::default(), auto: false, end: Pos::default() }
    }
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            Kind::Ident | Kind::Number => write!(f, "{} '{}'", self.kind, self.lit),
            Kind::Percent => write!(f, "phần trăm '{}%'", self.lit),
            Kind::String => write!(f, "chuỗi {}", crate::gofmt::quote(&self.lit)),
            Kind::Semi if self.auto => f.write_str("xuống dòng"),
            _ => write!(f, "'{}'", self.kind),
        }
    }
}
