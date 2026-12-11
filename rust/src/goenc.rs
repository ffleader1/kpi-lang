//! Ghi JSON và YAML theo đúng định dạng bản Go dùng (`encoding/json` MarshalIndent và
//! `gopkg.in/yaml.v3` Marshal), để đầu ra của hai bản giống nhau từng byte.

use crate::gofmt::{format_g, format_json_float};
use crate::yaml::resolve_plain;
use serde::Serialize;
use serde_json::{Number, Value};

// ───────────────────────── JSON ─────────────────────────

/// JSON thụt lề 2 dấu cách như `json.MarshalIndent(v, "", "  ")` của Go (không có xuống dòng cuối).
pub fn to_json<T: Serialize + ?Sized>(v: &T) -> String {
    let v = serde_json::to_value(v).expect("serialize JSON");
    let mut out = String::new();
    write_json(&mut out, &v, 0);
    out
}

fn json_number(n: &Number) -> String {
    if let Some(i) = n.as_i64() {
        return i.to_string();
    }
    if let Some(u) = n.as_u64() {
        return u.to_string();
    }
    format_json_float(n.as_f64().unwrap_or(0.0))
}

fn json_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            // Go thoát các ký tự HTML và U+2028/U+2029
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn indent(out: &mut String, n: usize) {
    for _ in 0..n {
        out.push_str("  ");
    }
}

fn write_json(out: &mut String, v: &Value, lvl: usize) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => out.push_str(&json_number(n)),
        Value::String(s) => json_string(out, s),
        Value::Array(a) => {
            if a.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push('\n');
                indent(out, lvl + 1);
                write_json(out, x, lvl + 1);
            }
            out.push('\n');
            indent(out, lvl);
            out.push(']');
        }
        Value::Object(m) => {
            if m.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            for (i, (k, x)) in m.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push('\n');
                indent(out, lvl + 1);
                json_string(out, k);
                out.push_str(": ");
                write_json(out, x, lvl + 1);
            }
            out.push('\n');
            indent(out, lvl);
            out.push('}');
        }
    }
}

// ───────────────────────── YAML ─────────────────────────

/// YAML như `yaml.Marshal` của yaml.v3 (thụt lề 4, không gập dòng dài).
///
/// Giá trị `null` của các khóa là danh sách trong bản Go (slice rỗng) được ghi `[]` như yaml.v3.
pub fn to_yaml<T: Serialize + ?Sized>(v: &T) -> String {
    let v = serde_json::to_value(v).expect("serialize YAML");
    let mut e = YamlEmitter { out: String::new(), column: 0, indention: true };
    e.node(&v, Ctx::Root, -1, None);
    if !e.out.ends_with('\n') {
        e.out.push('\n');
    }
    e.out
}

/// Các khóa mà bản Go là slice: null (slice rỗng) ghi thành `[]`.
const SLICE_KEYS: &[&str] = &["args", "list", "levels", "grades", "parts"];

#[derive(Clone, Copy, PartialEq)]
enum Ctx {
    Root,
    /// giá trị của một khóa trong mapping khối
    MapValue,
    /// phần tử của sequence khối
    SeqItem,
}

struct YamlEmitter {
    out: String,
    column: usize,
    /// từ đầu dòng tới giờ chỉ có thụt lề và dấu "- "
    indention: bool,
}

fn is_old_bool(s: &str) -> bool {
    matches!(s, "y" | "Y" | "yes" | "Yes" | "YES" | "on" | "On" | "ON" | "n" | "N" | "no" | "No" | "NO" | "off" | "Off" | "OFF")
}

/// ^[-+]?[0-9][0-9_]*(?::[0-5]?[0-9])+(?:\.[0-9_]*)?$
fn is_base60_float(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    if i >= b.len() || !b[i].is_ascii_digit() {
        return false;
    }
    while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'_') {
        i += 1;
    }
    let mut groups = 0;
    while i < b.len() && b[i] == b':' {
        i += 1;
        let st = i;
        while i < b.len() && b[i].is_ascii_digit() && i - st < 2 {
            i += 1;
        }
        let g = &s[st..i];
        if g.is_empty() || (g.len() == 2 && g.as_bytes()[0] > b'5') {
            return false;
        }
        groups += 1;
    }
    if groups == 0 {
        return false;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'_') {
            i += 1;
        }
    }
    i == b.len()
}

/// `is_printable` của libyaml (theo bản yaml.v3).
fn printable(c: char) -> bool {
    let v = c as u32;
    v == 0x0A
        || (0x20..=0x7E).contains(&v)
        || (0xA0..=0xD7FF).contains(&v)
        || ((0xE000..=0xFFFD).contains(&v) && v != 0xFEFF)
}

struct Analysis {
    multiline: bool,
    flow_plain: bool,
    block_plain: bool,
    single_ok: bool,
    block_ok: bool,
}

fn is_blankz(c: Option<char>) -> bool {
    matches!(c, None | Some(' ') | Some('\t') | Some('\r') | Some('\n') | Some('\u{85}') | Some('\u{2028}') | Some('\u{2029}'))
}

fn is_break(c: char) -> bool {
    matches!(c, '\r' | '\n' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// `yaml_emitter_analyze_scalar` của libyaml.
fn analyze(s: &str) -> Analysis {
    if s.is_empty() {
        return Analysis { multiline: false, flow_plain: false, block_plain: true, single_ok: true, block_ok: false };
    }
    let chars: Vec<char> = s.chars().collect();
    let (mut flow_ind, mut block_ind) = (false, false);
    if s.starts_with("---") || s.starts_with("...") {
        flow_ind = true;
        block_ind = true;
    }
    let (mut leading_space, mut leading_break, mut trailing_space, mut trailing_break) = (false, false, false, false);
    let (mut break_space, mut space_break, mut previous_space, mut previous_break) = (false, false, false, false);
    let (mut line_breaks, mut special) = (false, false);
    let mut preceded_ws = true;
    let mut followed_ws = is_blankz(chars.get(1).copied());
    let n = chars.len();
    for i in 0..n {
        let c = chars[i];
        if i == 0 {
            match c {
                '#' | ',' | '[' | ']' | '{' | '}' | '&' | '*' | '!' | '|' | '>' | '\'' | '"' | '%' | '@' | '`' => {
                    flow_ind = true;
                    block_ind = true;
                }
                '?' | ':' => {
                    flow_ind = true;
                    if followed_ws {
                        block_ind = true;
                    }
                }
                '-' => {
                    if followed_ws {
                        flow_ind = true;
                        block_ind = true;
                    }
                }
                _ => {}
            }
        } else {
            match c {
                ',' | '?' | '[' | ']' | '{' | '}' => flow_ind = true,
                ':' => {
                    flow_ind = true;
                    if followed_ws {
                        block_ind = true;
                    }
                }
                '#' => {
                    if preceded_ws {
                        flow_ind = true;
                        block_ind = true;
                    }
                }
                _ => {}
            }
        }
        if !printable(c) {
            special = true;
        }
        if c == ' ' {
            if i == 0 {
                leading_space = true;
            }
            if i == n - 1 {
                trailing_space = true;
            }
            if previous_break {
                break_space = true;
            }
            previous_space = true;
            previous_break = false;
        } else if is_break(c) {
            line_breaks = true;
            if i == 0 {
                leading_break = true;
            }
            if i == n - 1 {
                trailing_break = true;
            }
            if previous_space {
                space_break = true;
            }
            previous_break = true;
            previous_space = false;
        } else {
            previous_space = false;
            previous_break = false;
        }
        preceded_ws = is_blankz(Some(c));
        followed_ws = is_blankz(chars.get(i + 2).copied());
    }
    let mut a = Analysis { multiline: line_breaks, flow_plain: true, block_plain: true, single_ok: true, block_ok: true };
    if leading_space || leading_break || trailing_space || trailing_break {
        a.flow_plain = false;
        a.block_plain = false;
    }
    if trailing_space {
        a.block_ok = false;
    }
    if break_space {
        a.flow_plain = false;
        a.block_plain = false;
        a.single_ok = false;
    }
    if space_break || special {
        a.flow_plain = false;
        a.block_plain = false;
        a.single_ok = false;
        a.block_ok = false;
    }
    if line_breaks {
        a.flow_plain = false;
        a.block_plain = false;
    }
    if flow_ind {
        a.flow_plain = false;
    }
    if block_ind {
        a.block_plain = false;
    }
    a
}

#[derive(PartialEq)]
enum Style {
    Plain,
    Single,
    Double,
    Literal,
}

/// Chọn kiểu viết chuỗi như yaml.v3 (`encoder.stringv`) + libyaml (`select_scalar_style`).
fn string_style(s: &str, simple_key: bool) -> Style {
    let (tag, _) = resolve_plain_for_encode(s);
    let can_plain = tag == "!!str" && !(is_base60_float(s) || is_old_bool(s));
    let mut style = if s.contains('\n') {
        Style::Literal
    } else if can_plain {
        Style::Plain
    } else {
        Style::Double
    };
    let a = analyze(s);
    if style == Style::Plain {
        if !a.block_plain || (s.is_empty() && simple_key) {
            style = Style::Single;
        }
    }
    if style == Style::Literal && (!a.block_ok || simple_key) {
        style = Style::Double;
    }
    if style == Style::Single && !a.single_ok {
        style = Style::Double;
    }
    let _ = a.multiline;
    style
}

fn resolve_plain_for_encode(s: &str) -> (&'static str, ()) {
    (resolve_plain(s).0, ())
}

fn double_quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        let v = c as u32;
        if !printable(c) || v == 0xFEFF || is_break(c) || c == '"' || c == '\\' {
            out.push('\\');
            match c {
                '\0' => out.push('0'),
                '\u{7}' => out.push('a'),
                '\u{8}' => out.push('b'),
                '\t' => out.push('t'),
                '\n' => out.push('n'),
                '\u{b}' => out.push('v'),
                '\u{c}' => out.push('f'),
                '\r' => out.push('r'),
                '\u{1b}' => out.push('e'),
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '\u{85}' => out.push('N'),
                '\u{a0}' => out.push('_'),
                '\u{2028}' => out.push('L'),
                '\u{2029}' => out.push('P'),
                _ => {
                    if v <= 0xFF {
                        out.push_str(&format!("x{:02X}", v));
                    } else if v <= 0xFFFF {
                        out.push_str(&format!("u{:04X}", v));
                    } else {
                        out.push_str(&format!("U{:08X}", v));
                    }
                }
            }
        } else {
            out.push(c);
        }
    }
    out.push('"');
    out
}

impl YamlEmitter {
    fn write(&mut self, s: &str) {
        self.out.push_str(s);
        self.column += s.chars().count();
        self.indention = false;
    }

    /// `yaml_emitter_write_indent`: xuống dòng nếu cần rồi thụt tới `indent`.
    fn write_indent(&mut self, indent: usize) {
        if !self.indention || self.column > indent {
            self.out.push('\n');
            self.column = 0;
        }
        while self.column < indent {
            self.out.push(' ');
            self.column += 1;
        }
        self.indention = true;
    }

    fn write_dash(&mut self) {
        self.out.push_str("- ");
        self.column += 2;
    }

    fn scalar(&mut self, s: &str, simple_key: bool, indent: i64, seq_item: bool) {
        match string_style(s, simple_key) {
            Style::Plain => self.write(s),
            Style::Single => self.write(&format!("'{}'", s.replace('\'', "''"))),
            Style::Double => self.write(&double_quoted(s)),
            Style::Literal => {
                let last_break = s.ends_with('\n');
                let chomp = if !last_break {
                    "-"
                } else if s == "\n" || s[..s.len() - 1].ends_with('\n') {
                    "+"
                } else {
                    ""
                };
                let hint = if s.starts_with(' ') || s.starts_with('\n') { "4" } else { "" };
                self.write(&format!("|{}{}", hint, chomp));
                self.out.push('\n');
                self.column = 0;
                // nội dung thụt theo khối con; dòng trống đầu nhập vào dòng tiêu đề (như yaml.v3)
                let ind = if seq_item { indent + 2 } else { next_indent(indent) } as usize;
                let body = s.strip_prefix('\n').unwrap_or(s);
                let mut breaks = true;
                for c in body.chars() {
                    if c == '\n' {
                        self.out.push('\n');
                        self.column = 0;
                        breaks = true;
                    } else {
                        if breaks {
                            self.out.push_str(&" ".repeat(ind));
                            self.column = ind;
                        }
                        self.out.push(c);
                        self.column += 1;
                        breaks = false;
                    }
                }
                self.indention = breaks;
            }
        }
    }

    fn node(&mut self, v: &Value, ctx: Ctx, indent: i64, key: Option<&str>) {
        let v = match (v, key) {
            (Value::Null, Some(k)) if SLICE_KEYS.contains(&k) => &Value::Array(Vec::new()),
            _ => v,
        };
        match v {
            Value::Null => self.write("null"),
            Value::Bool(b) => self.write(if *b { "true" } else { "false" }),
            Value::Number(n) => {
                let s = if let Some(i) = n.as_i64() {
                    i.to_string()
                } else if let Some(u) = n.as_u64() {
                    u.to_string()
                } else {
                    let f = n.as_f64().unwrap_or(0.0);
                    match format_g(f).as_str() {
                        "+Inf" => ".inf".into(),
                        "-Inf" => "-.inf".into(),
                        "NaN" => ".nan".into(),
                        s => s.to_string(),
                    }
                };
                self.write(&s);
            }
            Value::String(s) => self.scalar(s, false, indent, ctx == Ctx::SeqItem),
            Value::Array(a) => {
                if a.is_empty() {
                    self.write("[]");
                    return;
                }
                let ind = if ctx == Ctx::SeqItem { indent + 2 } else { next_indent(indent) };
                for x in a {
                    self.write_indent(ind as usize);
                    self.write_dash();
                    self.node(x, Ctx::SeqItem, ind, None);
                }
            }
            Value::Object(m) => {
                if m.is_empty() {
                    self.write("{}");
                    return;
                }
                let ind = if ctx == Ctx::SeqItem { indent + 2 } else { next_indent(indent) };
                for (k, x) in m {
                    self.write_indent(ind as usize);
                    self.scalar(k, true, ind, false);
                    self.write(":");
                    let block = match x {
                        Value::Array(a) => !a.is_empty(),
                        Value::Object(o) => !o.is_empty(),
                        _ => false,
                    };
                    if !block {
                        self.write(" ");
                    }
                    self.node(x, Ctx::MapValue, ind, Some(k));
                }
            }
        }
    }
}

/// Thụt lề của khối con (yaml.v3: làm tròn lên bội số 4 kế tiếp; gốc là 0).
fn next_indent(indent: i64) -> i64 {
    if indent < 0 {
        return 0;
    }
    4 * ((indent + 4) / 4)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn json_like_go() {
        let v = json!({"a": 1, "b": [1.5, 3600.0], "c": {}, "d": [], "e": "<x&y>", "f": null});
        assert_eq!(
            to_json(&v),
            "{\n  \"a\": 1,\n  \"b\": [\n    1.5,\n    3600\n  ],\n  \"c\": {},\n  \"d\": [],\n  \"e\": \"\\u003cx\\u0026y\\u003e\",\n  \"f\": null\n}"
        );
    }

    #[test]
    fn yaml_styles() {
        assert!(string_style("2", false) == Style::Double);
        assert!(string_style("%", false) == Style::Single);
        assert!(string_style("&&", false) == Style::Single);
        assert!(string_style("Tiêu đề: có hai chấm", false) == Style::Single);
        assert!(string_style("tasks.where(done)", false) == Style::Plain);
        assert!(string_style("yes", false) == Style::Double);
        assert!(string_style("", false) == Style::Double);
        assert!(string_style("2026-01-01", false) == Style::Double);
    }
}
