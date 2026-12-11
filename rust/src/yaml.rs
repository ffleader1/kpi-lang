//! Đọc YAML thành cây nút có số dòng, rồi giải mã chặt (khóa lạ là lỗi) theo cách của
//! `gopkg.in/yaml.v3` với `KnownFields(true)` mà bản Go dùng.

use yaml_rust2::parser::{Event, MarkedEventReceiver, Parser, Tag};
use yaml_rust2::scanner::{Marker, TScalarStyle};

/// Một nút YAML.
#[derive(Clone, Debug)]
pub struct Node {
    pub kind: NodeKind,
    pub line: usize,
    pub col: usize,
}

#[derive(Clone, Debug)]
pub enum NodeKind {
    Scalar { value: String, plain: bool, tag: Option<String> },
    Seq(Vec<Node>),
    Map(Vec<(Node, Node)>),
}

impl Node {
    /// Thẻ (tag) ngắn của nút, như `Node.ShortTag()` của yaml.v3.
    pub fn short_tag(&self) -> &'static str {
        match &self.kind {
            NodeKind::Seq(_) => "!!seq",
            NodeKind::Map(_) => "!!map",
            NodeKind::Scalar { value, plain, tag } => {
                if let Some(t) = tag {
                    return match t.as_str() {
                        "!!str" | "tag:yaml.org,2002:str" => "!!str",
                        "!!int" | "tag:yaml.org,2002:int" => "!!int",
                        "!!float" | "tag:yaml.org,2002:float" => "!!float",
                        "!!bool" | "tag:yaml.org,2002:bool" => "!!bool",
                        "!!null" | "tag:yaml.org,2002:null" => "!!null",
                        _ => "!!str",
                    };
                }
                if !*plain {
                    return "!!str";
                }
                resolve_plain(value).0
            }
        }
    }

    pub fn is_null(&self) -> bool {
        self.short_tag() == "!!null"
    }

    pub fn scalar(&self) -> Option<&str> {
        match &self.kind {
            NodeKind::Scalar { value, .. } => Some(value),
            _ => None,
        }
    }

    /// Mô tả nút cho thông báo lỗi kiểu yaml.v3: "!!str `abc`", "!!map"…
    pub fn describe(&self) -> String {
        match &self.kind {
            NodeKind::Scalar { value, .. } => {
                let mut v = value.clone();
                if v.chars().count() > 10 {
                    v = format!("{}...", v.chars().take(7).collect::<String>());
                }
                format!("{} `{}`", self.short_tag(), v)
            }
            _ => self.short_tag().to_string(),
        }
    }
}

/// Giá trị đã phân giải của một scalar trơn.
#[derive(Clone, Debug, PartialEq)]
pub enum Resolved {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str,
}

fn is_float_syntax(s: &str) -> bool {
    // ^[-+]?(\.[0-9]+|[0-9]+(\.[0-9]*)?)([eE][-+]?[0-9]+)?$
    let b = s.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let digits = |i: &mut usize| {
        let s = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i - s
    };
    if i < b.len() && b[i] == b'.' {
        i += 1;
        if digits(&mut i) == 0 {
            return false;
        }
    } else {
        if digits(&mut i) == 0 {
            return false;
        }
        if i < b.len() && b[i] == b'.' {
            i += 1;
            digits(&mut i);
        }
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        if digits(&mut i) == 0 {
            return false;
        }
    }
    i == b.len()
}

fn parse_go_int(s: &str) -> Option<i64> {
    let plain: String = s.chars().filter(|c| *c != '_').collect();
    let (neg, body) = match plain.strip_prefix('-') {
        Some(r) => (true, r.to_string()),
        None => (false, plain.strip_prefix('+').unwrap_or(&plain).to_string()),
    };
    if body.is_empty() {
        return None;
    }
    let (radix, digits) = if let Some(r) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        (16, r.to_string())
    } else if let Some(r) = body.strip_prefix("0o").or_else(|| body.strip_prefix("0O")) {
        (8, r.to_string())
    } else if let Some(r) = body.strip_prefix("0b").or_else(|| body.strip_prefix("0B")) {
        (2, r.to_string())
    } else if body.len() > 1 && body.starts_with('0') {
        (8, body[1..].to_string())
    } else {
        (10, body.clone())
    };
    if digits.is_empty() || digits.starts_with('+') || digits.starts_with('-') {
        return None;
    }
    let v = i128::from_str_radix(&digits, radix).ok()?;
    let v = if neg { -v } else { v };
    i64::try_from(v).ok()
}

/// Phân giải scalar trơn theo quy tắc của yaml.v3 (YAML 1.2 core, kèm vài điểm của 1.1).
pub fn resolve_plain(s: &str) -> (&'static str, Resolved) {
    match s {
        "" | "~" | "null" | "Null" | "NULL" => return ("!!null", Resolved::Null),
        "true" | "True" | "TRUE" => return ("!!bool", Resolved::Bool(true)),
        "false" | "False" | "FALSE" => return ("!!bool", Resolved::Bool(false)),
        ".inf" | ".Inf" | ".INF" | "+.inf" | "+.Inf" | "+.INF" => return ("!!float", Resolved::Float(f64::INFINITY)),
        "-.inf" | "-.Inf" | "-.INF" => return ("!!float", Resolved::Float(f64::NEG_INFINITY)),
        ".nan" | ".NaN" | ".NAN" => return ("!!float", Resolved::Float(f64::NAN)),
        _ => {}
    }
    let c = s.as_bytes()[0];
    if c.is_ascii_digit() || c == b'-' || c == b'+' || c == b'.' {
        if let Some(v) = parse_go_int(s) {
            return ("!!int", Resolved::Int(v));
        }
        if is_float_syntax(s) {
            if let Ok(v) = s.parse::<f64>() {
                return ("!!float", Resolved::Float(v));
            }
        }
        if is_timestamp(s) {
            return ("!!timestamp", Resolved::Str);
        }
    }
    ("!!str", Resolved::Str)
}

/// yaml.v3 chỉ gắn thẻ !!timestamp khi chuỗi là một ngày hợp lệ dạng 2006-1-2 (tháng, ngày 1–2 chữ số).
fn is_timestamp(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    if parts.len() != 3 || parts[0].len() != 4 || !(1..=2).contains(&parts[1].len()) || !(1..=2).contains(&parts[2].len()) {
        return false;
    }
    if !parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit())) {
        return false;
    }
    let (y, m, d): (i64, i64, i64) = (parts[0].parse().unwrap(), parts[1].parse().unwrap(), parts[2].parse().unwrap());
    if !(1..=12).contains(&m) {
        return false;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let dim = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][m as usize - 1];
    (1..=dim).contains(&d)
}

// ───────────────────────── đọc sự kiện thành cây ─────────────────────────

#[derive(Default)]
struct Builder {
    stack: Vec<(Node, Option<Node>, usize)>, // (nút đang dựng, khóa đang chờ giá trị, anchor)
    anchors: std::collections::HashMap<usize, Node>,
    docs: Vec<Node>,
}

impl Builder {
    fn push_value(&mut self, n: Node, anchor: usize) {
        if anchor > 0 {
            self.anchors.insert(anchor, n.clone());
        }
        match self.stack.last_mut() {
            None => self.docs.push(n),
            Some((parent, pending, _)) => match &mut parent.kind {
                NodeKind::Seq(v) => v.push(n),
                NodeKind::Map(v) => match pending.take() {
                    None => *pending = Some(n),
                    Some(k) => v.push((k, n)),
                },
                NodeKind::Scalar { .. } => {}
            },
        }
    }
}

fn tag_text(t: &Option<Tag>) -> Option<String> {
    t.as_ref().map(|t| {
        if t.handle == "!!" || t.handle == "tag:yaml.org,2002:" {
            format!("!!{}", t.suffix)
        } else {
            format!("{}{}", t.handle, t.suffix)
        }
    })
}

impl MarkedEventReceiver for Builder {
    fn on_event(&mut self, ev: Event, mark: Marker) {
        let (line, col) = (mark.line(), mark.col());
        match ev {
            Event::Scalar(value, style, anchor, tag) => {
                let plain = matches!(style, TScalarStyle::Plain);
                let n = Node { kind: NodeKind::Scalar { value, plain, tag: tag_text(&tag) }, line, col };
                self.push_value(n, anchor);
            }
            Event::SequenceStart(anchor, _) => {
                self.stack.push((Node { kind: NodeKind::Seq(Vec::new()), line, col }, None, anchor));
            }
            Event::MappingStart(anchor, _) => {
                self.stack.push((Node { kind: NodeKind::Map(Vec::new()), line, col }, None, anchor));
            }
            Event::SequenceEnd | Event::MappingEnd => {
                if let Some((n, _, anchor)) = self.stack.pop() {
                    self.push_value(n, anchor);
                }
            }
            Event::Alias(id) => {
                let n = self.anchors.get(&id).cloned().unwrap_or(Node {
                    kind: NodeKind::Scalar { value: String::new(), plain: true, tag: None },
                    line,
                    col,
                });
                self.push_value(n, 0);
            }
            _ => {}
        }
    }
}

/// Đọc tài liệu YAML đầu tiên. `Ok(None)` nếu tệp không có tài liệu nào (yaml.v3 báo EOF).
pub fn parse_document(src: &str) -> Result<Option<Node>, String> {
    let mut b = Builder::default();
    let mut p = Parser::new_from_str(src);
    if let Err(e) = p.load(&mut b, false) {
        let m = e.marker();
        return Err(format!("yaml: line {}: {}", m.line(), e.info()));
    }
    Ok(b.docs.into_iter().next())
}

// ───────────────────────── giải mã chặt ─────────────────────────

/// Bộ gom lỗi khi giải mã (như `yaml.TypeError` của yaml.v3: tiếp tục và gom mọi lỗi).
#[derive(Default)]
pub struct Decoder {
    pub errors: Vec<String>,
}

impl Decoder {
    pub fn err(&mut self, line: usize, msg: String) {
        self.errors.push(format!("line {}: {}", line, msg));
    }

    pub fn finish(self) -> Result<(), String> {
        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(format!("yaml: unmarshal errors:\n  {}", self.errors.join("\n  ")))
        }
    }

    /// Khóa trùng trong một mapping: như yaml.v3, báo mọi cặp trùng; trả true nếu có (khi đó
    /// yaml.v3 bỏ qua cả mapping này).
    fn dups(&mut self, n: &Node) -> bool {
        let NodeKind::Map(entries) = &n.kind else { return false };
        let before = self.errors.len();
        let key = |k: &Node| -> (u8, String) {
            match &k.kind {
                NodeKind::Scalar { value, .. } => (0, value.clone()),
                NodeKind::Seq(_) => (1, String::new()),
                NodeKind::Map(_) => (2, String::new()),
            }
        };
        for i in 0..entries.len() {
            for j in i + 1..entries.len() {
                let (ki, kj) = (&entries[i].0, &entries[j].0);
                if key(ki) == key(kj) {
                    self.err(kj.line, format!("mapping key {} already defined at line {}", crate::gofmt::quote(&key(kj).1), ki.line));
                }
            }
        }
        self.errors.len() > before
    }

    /// Báo lỗi "không giải mã được" cho một nút sai loại (mapping thì kiểm tra khóa trùng trước, như yaml.v3).
    fn type_err(&mut self, n: &Node, into: &str) {
        if matches!(n.kind, NodeKind::Map(_)) && self.dups(n) {
            return;
        }
        self.err(n.line, format!("cannot unmarshal {} into {}", n.describe(), into));
    }

    /// Duyệt một mapping; báo lỗi nếu nút không phải mapping.
    pub fn map<'n>(&mut self, n: &'n Node, into: &str) -> Vec<(&'n str, &'n Node, usize)> {
        match &n.kind {
            NodeKind::Map(entries) => {
                if self.dups(n) {
                    return Vec::new();
                }
                entries.iter().map(|(k, v)| (k.scalar().unwrap_or(""), v, k.line)).collect()
            }
            _ => {
                if !n.is_null() {
                    self.type_err(n, into);
                }
                Vec::new()
            }
        }
    }

    pub fn seq<'n>(&mut self, n: &'n Node, into: &str) -> Vec<&'n Node> {
        match &n.kind {
            NodeKind::Seq(items) => items.iter().collect(),
            _ => {
                if !n.is_null() {
                    self.type_err(n, into);
                }
                Vec::new()
            }
        }
    }

    /// Giải mã vào chuỗi: mọi scalar không null đều lấy nguyên văn (như yaml.v3).
    pub fn string(&mut self, n: &Node) -> String {
        match &n.kind {
            NodeKind::Scalar { value, .. } => {
                if n.is_null() {
                    String::new()
                } else {
                    value.clone()
                }
            }
            _ => {
                self.type_err(n, "string");
                String::new()
            }
        }
    }

    pub fn float(&mut self, n: &Node) -> Option<f64> {
        if n.is_null() {
            return None;
        }
        if let NodeKind::Scalar { value, plain: true, tag: None } = &n.kind {
            match resolve_plain(value).1 {
                Resolved::Int(i) => return Some(i as f64),
                Resolved::Float(f) => return Some(f),
                _ => {}
            }
        }
        if let NodeKind::Scalar { value, tag: Some(t), .. } = &n.kind {
            if t == "!!float" || t == "!!int" {
                if let Ok(f) = value.parse::<f64>() {
                    return Some(f);
                }
            }
        }
        self.type_err(n, "float64");
        None
    }

    pub fn int(&mut self, n: &Node) -> Option<i64> {
        if n.is_null() {
            return None;
        }
        if let NodeKind::Scalar { value, plain: true, tag: None } = &n.kind {
            match resolve_plain(value).1 {
                Resolved::Int(i) => return Some(i),
                // yaml.v3 nhận số thực vào trường số nguyên (cắt phần lẻ)
                Resolved::Float(f) if f <= i64::MAX as f64 && f >= i64::MIN as f64 => return Some(f as i64),
                _ => {}
            }
        }
        self.type_err(n, "int");
        None
    }

    pub fn bool(&mut self, n: &Node) -> Option<bool> {
        if n.is_null() {
            return None;
        }
        if let NodeKind::Scalar { value, plain: true, tag: None } = &n.kind {
            if let Resolved::Bool(b) = resolve_plain(value).1 {
                return Some(b);
            }
        }
        self.type_err(n, "bool");
        None
    }

    pub fn unknown_field(&mut self, line: usize, key: &str, ty: &str) {
        self.err(line, format!("field {} not found in type {}", key, ty));
    }
}
