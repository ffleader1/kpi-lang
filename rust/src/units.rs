//! Thứ nguyên và đơn vị đo — tương ứng `units.go`.

use crate::gofmt::{format_f, quote};
use crate::syntax::UnitExpr;
use std::collections::BTreeMap;
use std::fmt;

/// Vector thứ nguyên: tên thứ nguyên gốc → số mũ (không giữ số mũ 0).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dim(pub BTreeMap<String, i64>);

impl Dim {
    pub fn one(name: &str) -> Dim {
        let mut m = BTreeMap::new();
        m.insert(name.to_string(), 1);
        Dim(m)
    }

    pub(crate) fn with(name: &str, p: i64) -> Dim {
        let mut m = BTreeMap::new();
        m.insert(name.to_string(), p);
        Dim(m)
    }

    /// Nhân (sign = 1) hoặc chia (sign = −1) thứ nguyên.
    pub fn mul(&self, e: &Dim, sign: i64) -> Dim {
        let mut o = self.0.clone();
        for (k, v) in &e.0 {
            let n = o.get(k).copied().unwrap_or(0) + sign * v;
            if n == 0 {
                o.remove(k);
            } else {
                o.insert(k.clone(), n);
            }
        }
        o.retain(|_, v| *v != 0);
        Dim(o)
    }

    pub fn dimensionless(&self) -> bool {
        self.0.values().all(|v| *v == 0)
    }

    pub fn map(&self) -> &BTreeMap<String, i64> {
        &self.0
    }
}

fn dim_display(k: &str) -> &str {
    match k {
        "time" => "thời gian",
        "length" => "độ dài",
        "mass" => "khối lượng",
        "energy" => "năng lượng",
        _ => k,
    }
}

impl fmt::Display for Dim {
    /// Hiển thị dạng "VND/round" hoặc "1" nếu không thứ nguyên.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut num = Vec::new();
        let mut den = Vec::new();
        for (k, &v) in &self.0 {
            let name = dim_display(k);
            if v == 1 {
                num.push(name.to_string());
            } else if v > 1 {
                num.push(format!("{}^{}", name, v));
            } else if v == -1 {
                den.push(name.to_string());
            } else if v < -1 {
                den.push(format!("{}^{}", name, -v));
            }
        }
        let mut s = num.join("*");
        if s.is_empty() {
            s = "1".into();
        }
        if !den.is_empty() {
            s += "/";
            s += &den.join("/");
        }
        f.write_str(&s)
    }
}

/// Một đơn vị cụ thể: thứ nguyên + hệ số quy về đơn vị gốc.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Unit {
    pub dim: Dim,
    pub scale: f64,
    pub name: String,
}

impl Unit {
    pub fn new(dim: Dim, scale: f64, name: &str) -> Unit {
        Unit { dim, scale, name: name.to_string() }
    }
}

impl fmt::Display for Unit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.name.is_empty() {
            f.write_str(&self.name)
        } else {
            write!(f, "{}", self.dim)
        }
    }
}

const BUILTIN: &[(&str, &str, i64, f64, &str)] = &[
    // tên, thứ nguyên, mũ, hệ số, tên hiển thị
    ("1", "", 0, 1.0, "1"),
    ("x", "", 0, 1.0, "x"),
    ("pct", "", 0, 0.01, "%"),
    ("%", "", 0, 0.01, "%"),
    ("bp", "", 0, 0.0001, "bp"),
    ("second", "time", 1, 1.0, "second"),
    ("s", "time", 1, 1.0, "second"),
    ("minute", "time", 1, 60.0, "minute"),
    ("min", "time", 1, 60.0, "minute"),
    ("hour", "time", 1, 3600.0, "hour"),
    ("h", "time", 1, 3600.0, "hour"),
    ("day", "time", 1, 86400.0, "day"),
    ("week", "time", 1, 604800.0, "week"),
    ("m", "length", 1, 1.0, "m"),
    ("km", "length", 1, 1000.0, "km"),
    ("mile", "length", 1, 1609.344, "mile"),
    ("m2", "length", 2, 1.0, "m2"),
    ("ha", "length", 2, 10000.0, "ha"),
    ("m3", "length", 3, 1.0, "m3"),
    ("l", "length", 3, 0.001, "l"),
    ("g", "mass", 1, 0.001, "g"),
    ("kg", "mass", 1, 1.0, "kg"),
    ("t", "mass", 1, 1000.0, "t"),
    ("kWh", "energy", 1, 1.0, "kWh"),
    ("MWh", "energy", 1, 1000.0, "MWh"),
    ("VND", "VND", 1, 1.0, "VND"),
    ("USD", "USD", 1, 1.0, "USD"),
    ("EUR", "EUR", 1, 1.0, "EUR"),
    ("point", "point", 1, 1.0, "point"),
    ("task", "task", 1, 1.0, "task"),
];

/// Đơn vị có sẵn theo tên.
pub fn builtin(name: &str) -> Option<Unit> {
    BUILTIN.iter().find(|b| b.0 == name).map(|b| {
        let dim = if b.1.is_empty() { Dim::default() } else { Dim::with(b.1, b.2) };
        Unit::new(dim, b.3, b.4)
    })
}

pub(crate) fn builtin_names() -> impl Iterator<Item = &'static str> {
    BUILTIN.iter().map(|b| b.0)
}

/// Đơn vị % (nơi chỉ nhận phần trăm).
pub fn pct_unit() -> Unit {
    builtin("pct").unwrap()
}

/// Bảng đơn vị: đơn vị có sẵn + đơn vị tự khai báo.
#[derive(Clone, Debug, Default)]
pub struct UnitTable {
    custom: BTreeMap<String, Unit>,
}

impl UnitTable {
    pub fn new() -> UnitTable {
        UnitTable::default()
    }

    /// Khai báo một đơn vị là bội số của đơn vị khác (`unit trieuDong = 1000000 VND`).
    pub fn alias(&mut self, id: &str, u: Unit) {
        self.custom.insert(id.to_string(), u);
    }

    /// Đơn vị đếm mới, thứ nguyên riêng.
    pub fn declare(&mut self, id: &str) {
        self.custom.insert(id.to_string(), Unit::new(Dim::one(id), 1.0, id));
    }

    /// Các đơn vị tự khai báo (tên → đơn vị), xếp theo tên.
    pub fn custom(&self) -> &BTreeMap<String, Unit> {
        &self.custom
    }

    pub(crate) fn has_custom(&self, id: &str) -> bool {
        self.custom.contains_key(id)
    }

    pub(crate) fn atom(&self, name: &str) -> Option<Unit> {
        if let Some(u) = self.custom.get(name) {
            return Some(u.clone());
        }
        builtin(name)
    }

    fn names(&self) -> Vec<String> {
        let mut out: Vec<String> = builtin_names().map(String::from).collect();
        out.extend(self.custom.keys().cloned());
        out.sort();
        out
    }

    /// Dựng đơn vị từ cây cú pháp đơn vị.
    pub fn from_expr(&self, e: &UnitExpr) -> Result<Unit, String> {
        let mut res = Unit::new(Dim::default(), 1.0, &e.to_text());
        for term in &e.terms {
            let u = if term.name == "1" { builtin("1") } else { self.atom(&term.name) };
            let u = match u {
                Some(u) => u,
                None => {
                    return Err(format!(
                        "đơn vị '{}' chưa được khai báo{} (thêm 'unit {}' nếu là đơn vị đếm mới)",
                        term.name,
                        crate::types::suggest(&term.name, &self.names()),
                        term.name
                    ))
                }
            };
            let (sign, n) = if term.pow < 0 { (-1, -term.pow) } else { (1, term.pow) };
            for _ in 0..n {
                res.dim = res.dim.mul(&u.dim, sign);
                if sign > 0 {
                    res.scale *= u.scale;
                } else {
                    res.scale /= u.scale;
                }
            }
        }
        if e.terms.len() == 1 && e.terms[0].pow == 1 {
            if let Some(u) = self.atom(&e.terms[0].name) {
                res.name = u.name;
            }
        }
        Ok(res)
    }

    /// Đọc biểu thức đơn vị dạng chuỗi: "VND/round", "m3/ha", "kWh*h".
    pub fn parse(&self, expr: &str) -> Result<Unit, String> {
        let s = expr.trim();
        if s.is_empty() {
            return Err("đơn vị trống".into());
        }
        let low = s.to_lowercase();
        if low.contains(" or ") || low.contains("hoặc") {
            return Err(format!("đơn vị {} có 'hoặc' — mỗi đại lượng chỉ được có MỘT đơn vị", quote(s)));
        }
        let mut res = Unit::new(Dim::default(), 1.0, s);
        let mut sign = 1;
        let mut cur = String::new();
        let flush = |cur: &mut String, sign: i64, res: &mut Unit| -> Result<(), String> {
            let a0 = cur.trim().to_string();
            cur.clear();
            if a0.is_empty() {
                return Err(format!("đơn vị {} bị thiếu thành phần", quote(s)));
            }
            let mut a = a0.as_str();
            let mut pow = 1i64;
            if let Some(i) = a.find('^') {
                if i > 0 {
                    pow = a[i + 1..].parse().map_err(|_| format!("số mũ sai trong {}", quote(a)))?;
                    a = &a[..i];
                }
            }
            let u = self.atom(a).ok_or_else(|| format!("đơn vị {} chưa được khai báo (thêm vào mục units:)", quote(a)))?;
            for _ in 0..pow.max(0) {
                res.dim = res.dim.mul(&u.dim, sign);
                if sign > 0 {
                    res.scale *= u.scale;
                } else {
                    res.scale /= u.scale;
                }
            }
            Ok(())
        };
        for r in s.chars() {
            if r == '/' || r == '*' {
                flush(&mut cur, sign, &mut res)?;
                sign = if r == '/' { -1 } else { 1 };
                continue;
            }
            cur.push(r);
        }
        flush(&mut cur, sign, &mut res)?;
        if let Some(bu) = builtin(s) {
            res.name = bu.name;
        }
        Ok(res)
    }
}

pub(crate) fn display_dim(u: &Unit) -> String {
    if u.dim.dimensionless() {
        return "không thứ nguyên (%, x)".into();
    }
    u.dim.to_string()
}

pub(crate) fn display_dim_of(d: &Dim) -> String {
    if d.dimensionless() {
        return "không thứ nguyên (%, x)".into();
    }
    d.to_string()
}

/// In số gọn theo kiểu Việt Nam (`fmtNum` của Go).
pub fn fmt_num(v: f64, nd: usize) -> String {
    if v.is_nan() {
        return "—".into();
    }
    if (v - v.round()).abs() < 1e-9 && v.abs() < 1e15 {
        return group_thousands(&format!("{}", v.round() as i64));
    }
    let s = format_f(v, nd);
    // như Go: TrimRight(TrimRight(s, "0"), ".")
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    let mut parts = s.splitn(2, '.');
    let int = parts.next().unwrap_or("");
    let mut out = group_thousands(int);
    if let Some(fr) = parts.next() {
        out += ",";
        out += fr;
    }
    out
}

fn group_thousands(s: &str) -> String {
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s),
    };
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len();
    let mut b = String::new();
    for (i, c) in chars.iter().enumerate() {
        if i > 0 && (n - i) % 3 == 0 {
            b.push('.');
        }
        b.push(*c);
    }
    if neg {
        format!("-{}", b)
    } else {
        b
    }
}
