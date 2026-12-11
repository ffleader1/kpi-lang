//! Tiện ích bắt chước định dạng của thư viện chuẩn Go (`%q`, `strconv.FormatFloat`, `unicode.*`)
//! để thông báo và đầu ra của bản Rust giống hệt bản Go.

use crate::unicode_tables::{DIGIT, LETTER, PRINT};

fn in_table(t: &[(u32, u32)], c: char) -> bool {
    let c = c as u32;
    t.binary_search_by(|&(lo, hi)| {
        if hi < c {
            std::cmp::Ordering::Less
        } else if lo > c {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    })
    .is_ok()
}

/// `unicode.IsLetter` của Go.
pub fn is_letter(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphabetic();
    }
    in_table(LETTER, c)
}

/// `unicode.IsDigit` của Go (mọi chữ số thập phân Unicode, nhóm Nd).
pub fn is_unicode_digit(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_digit();
    }
    in_table(DIGIT, c)
}

/// `unicode.IsPrint` của Go.
pub fn is_print(c: char) -> bool {
    if c.is_ascii() {
        return (' '..='~').contains(&c);
    }
    in_table(PRINT, c)
}

fn escape_into(out: &mut String, r: char, quote: char) {
    if r == quote || r == '\\' {
        out.push('\\');
        out.push(r);
        return;
    }
    if is_print(r) {
        out.push(r);
        return;
    }
    match r {
        '\u{7}' => out.push_str("\\a"),
        '\u{8}' => out.push_str("\\b"),
        '\u{c}' => out.push_str("\\f"),
        '\n' => out.push_str("\\n"),
        '\r' => out.push_str("\\r"),
        '\t' => out.push_str("\\t"),
        '\u{b}' => out.push_str("\\v"),
        _ => {
            let v = r as u32;
            if v < 0x20 || v == 0x7f {
                out.push_str(&format!("\\x{:02x}", v));
            } else if v < 0x10000 {
                out.push_str(&format!("\\u{:04x}", v));
            } else {
                out.push_str(&format!("\\U{:08x}", v));
            }
        }
    }
}

/// `strconv.Quote` / `%q` cho chuỗi.
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for r in s.chars() {
        escape_into(&mut out, r, '"');
    }
    out.push('"');
    out
}

/// `strconv.QuoteRune` / `%q` cho một ký tự.
pub fn quote_rune(r: char) -> String {
    let mut out = String::from("'");
    escape_into(&mut out, r, '\'');
    out.push('\'');
    out
}

/// `strings.ToLower` (ánh xạ đơn giản từng ký tự như Go).
pub fn to_lower(s: &str) -> String {
    s.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect()
}

/// `math.Max` của Go: lan truyền NaN (khác `f64::max` của Rust), Max(+0, −0) = +0.
pub fn go_max(a: f64, b: f64) -> f64 {
    if a == f64::INFINITY || b == f64::INFINITY {
        return f64::INFINITY;
    }
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == 0.0 && a == b {
        return if a.is_sign_negative() { b } else { a };
    }
    if a > b {
        a
    } else {
        b
    }
}

/// `math.Min` của Go: lan truyền NaN, Min(−0, +0) = −0.
pub fn go_min(a: f64, b: f64) -> f64 {
    if a == f64::NEG_INFINITY || b == f64::NEG_INFINITY {
        return f64::NEG_INFINITY;
    }
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == 0.0 && a == b {
        return if a.is_sign_negative() { a } else { b };
    }
    if a < b {
        a
    } else {
        b
    }
}

/// `strconv.FormatFloat(v, 'f', nd, 64)`.
pub fn format_f(v: f64, nd: usize) -> String {
    format!("{:.*}", nd, v)
}

/// Phần chữ số và số mũ thập phân ngắn nhất (giống thuật toán "shortest" của Go):
/// trả (dấu âm, các chữ số, vị trí dấu thập phân `dp` sao cho giá trị = 0.d1d2… × 10^dp).
fn shortest_digits(v: f64) -> (bool, String, i32) {
    let neg = v.is_sign_negative();
    let a = v.abs();
    if a == 0.0 {
        return (neg, "0".to_string(), 1);
    }
    // `{:e}` của Rust cho biểu diễn ngắn nhất dạng d.ddde±x
    let s = format!("{:e}", a);
    let (mant, exp) = s.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let digits = digits.trim_end_matches('0').to_string();
    let digits = if digits.is_empty() { "0".to_string() } else { digits };
    (neg, digits, exp + 1)
}

fn fmt_e(neg: bool, digits: &str, dp: i32) -> String {
    let mut s = String::new();
    if neg {
        s.push('-');
    }
    s.push_str(&digits[..1]);
    if digits.len() > 1 {
        s.push('.');
        s.push_str(&digits[1..]);
    }
    let e = dp - 1;
    s.push('e');
    if e < 0 {
        s.push('-');
    } else {
        s.push('+');
    }
    let ea = e.abs();
    if ea < 10 {
        s.push('0');
    }
    s.push_str(&ea.to_string());
    s
}

fn fmt_f_digits(neg: bool, digits: &str, dp: i32) -> String {
    let mut s = String::new();
    if neg {
        s.push('-');
    }
    if dp <= 0 {
        s.push_str("0.");
        for _ in 0..(-dp) {
            s.push('0');
        }
        s.push_str(digits);
    } else if dp as usize >= digits.len() {
        s.push_str(digits);
        for _ in 0..(dp as usize - digits.len()) {
            s.push('0');
        }
    } else {
        s.push_str(&digits[..dp as usize]);
        s.push('.');
        s.push_str(&digits[dp as usize..]);
    }
    s
}

/// `strconv.FormatFloat(v, 'g', -1, 64)` (dùng trong YAML của yaml.v3).
pub fn format_g(v: f64) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "+Inf".into() } else { "-Inf".into() };
    }
    let (neg, digits, dp) = shortest_digits(v);
    // Go: với độ chính xác "ngắn nhất", dùng %e khi số mũ < -4 hoặc ≥ 6
    let exp = dp - 1;
    if exp < -4 || exp >= 6 {
        return fmt_e(neg, &digits, dp);
    }
    fmt_f_digits(neg, &digits, dp)
}

/// Định dạng số thực như `encoding/json` của Go.
pub fn format_json_float(v: f64) -> String {
    if !v.is_finite() {
        return "null".into();
    }
    let a = v.abs();
    if a != 0.0 && (a < 1e-6 || a >= 1e21) {
        let (neg, digits, dp) = shortest_digits(v);
        let mut s = fmt_e(neg, &digits, dp);
        // Go: e-07 → e-7
        if let Some(i) = s.find("e-0") {
            s.remove(i + 2);
        }
        return s;
    }
    let (neg, digits, dp) = shortest_digits(v);
    fmt_f_digits(neg && v != 0.0, &digits, dp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floats_like_go() {
        assert_eq!(format_json_float(3600.0), "3600");
        assert_eq!(format_json_float(0.3), "0.3");
        assert_eq!(format_json_float(1e-7), "1e-7");
        assert_eq!(format_json_float(1e21), "1e+21");
        assert_eq!(format_json_float(0.8333333333333334), "0.8333333333333334");
        assert_eq!(format_json_float(-0.0), "0");
        assert_eq!(format_json_float(1609.344), "1609.344");
        assert_eq!(format_g(1e6), "1e+06");
        assert_eq!(format_g(604800.0), "604800");
        assert_eq!(format_g(0.0001), "0.0001");
        assert_eq!(format_g(0.00001), "1e-05");
        assert_eq!(format_g(1234567.0), "1.234567e+06");
        assert_eq!(format_g(0.05), "0.05");
        assert_eq!(quote("a\"b\n\u{200b}é"), "\"a\\\"b\\n\\u200bé\"");
        assert_eq!(quote_rune('“'), "'“'");
        assert_eq!(quote_rune('\0'), "'\\x00'");
    }
}
