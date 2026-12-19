//! v4 (SPEC §17): hợp đồng với chương trình nhúng (`Host`, HOST01), chữ mô tả theo tham số
//! (`{tenThamSo}` trong what / note, DOC02), nguồn số liệu tự động `feed("…")`, loại và thuộc
//! tính của người (`kind`, `attr("…")`). Giống hệt `go/v4.go`.

use std::collections::BTreeMap;

use crate::check::Checker;
use crate::diag::Diagnostics;
use crate::program::{DeclRef, KpiId, Meta, Package, Param};
use crate::syntax::{Expr, Pos};

/// Những gì chương trình nhúng (vd dashboard) thật sự gửi trong tệp số liệu. Truyền qua
/// `Options::host` thì trình kiểm tra báo HOST01 khi bộ KPI dùng thứ chương trình không gửi —
/// lúc lưu bộ KPI, thay vì lúc chấm ra sai. None = không kiểm tra.
#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
pub struct Host {
    /// Trường của việc mà chương trình điền (tên như trong KPIL: done, onTime, proof, weight…).
    #[serde(default)]
    pub task_fields: Vec<String>,
    /// Có gửi số nhập tay theo từng kỳ con (measures.*.periods) không: cần cho agg = sum | mean | min | max.
    #[serde(default)]
    pub periods: bool,
    /// Tên các nguồn số liệu tự động chương trình gửi trong `feeds:` (vd "giai_ngan").
    #[serde(default)]
    pub feeds: Vec<String>,
    /// Thuộc tính của người chương trình gửi trong `people[].attrs` (vd "khoi").
    #[serde(default)]
    pub person_attrs: Vec<String>,
}

fn or_none(xs: &[String]) -> String {
    if xs.is_empty() {
        "(không có)".to_string()
    } else {
        xs.join(", ")
    }
}

/// HOST01 cho mỗi thứ gói (và các gói nó import) dùng mà chương trình nhúng không gửi.
pub(crate) fn check_host(pkg: &Package, h: &Host, d: &mut Diagnostics) {
    let mut pkgs: Vec<&Package> = vec![pkg];
    pkgs.extend(pkg.imports.values());
    for p in pkgs {
        for (f, pos) in &p.used_fields {
            if !h.task_fields.iter().any(|x| x == f) {
                d.add_with(
                    None,
                    "HOST01",
                    pos.clone(),
                    "",
                    &format!(
                        "bộ KPI dùng trường '{}' của việc nhưng chương trình nhúng không gửi trường này nên mọi việc sẽ coi như không có",
                        f
                    ),
                    &format!("Sửa chương trình nhúng để gửi tasks[].{}, hoặc bỏ trường này khỏi công thức.", f),
                );
            }
        }
        for (a, pos) in &p.used_attrs {
            if !h.person_attrs.iter().any(|x| x == a) {
                d.add_with(
                    None,
                    "HOST01",
                    pos.clone(),
                    "",
                    &format!("template chọn người theo attr({}) nhưng chương trình nhúng không gửi thuộc tính này", crate::gofmt::quote(a)),
                    &format!("Thuộc tính chương trình gửi: {}.", or_none(&h.person_attrs)),
                );
            }
        }
        for m in &p.measures {
            let subj = format!("measure {}", m.name);
            if !m.feed.is_empty() && !h.feeds.iter().any(|x| *x == m.feed) {
                d.add_with(
                    None,
                    "HOST01",
                    m.pos.clone(),
                    &subj,
                    &format!(
                        "measure '{}' lấy số từ feed({}) nhưng chương trình nhúng không có nguồn này",
                        m.name,
                        crate::gofmt::quote(&m.feed)
                    ),
                    &format!("Nguồn chương trình có: {}.", or_none(&h.feeds)),
                );
            }
            if (m.input || !m.feed.is_empty()) && m.agg != "last" && !h.periods {
                d.add_with(
                    None,
                    "HOST01",
                    m.pos.clone(),
                    &subj,
                    &format!(
                        "measure '{}' có agg = {} nhưng chương trình nhúng chỉ gửi số kỳ mới nhất (không gửi periods) nên sẽ chỉ tính kỳ cuối",
                        m.name, m.agg
                    ),
                    "Sửa chương trình nhúng để gửi số từng kỳ (periods), hoặc dùng agg = last.",
                );
            }
        }
    }
}

// ───────────────────────── chữ mô tả theo tham số ─────────────────────────

/// Các chỗ `{ten}` / `{goi.ten}` trong chữ: (vị trí byte đầu, cuối, tên).
fn placeholders(s: &str) -> Vec<(usize, usize, &str)> {
    let b = s.as_bytes();
    let ident_start = |c: u8| c.is_ascii_alphabetic() || c == b'_';
    let ident_char = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'{' {
            let mut j = i + 1;
            let mut ok = j < b.len() && ident_start(b[j]);
            if ok {
                while j < b.len() && ident_char(b[j]) {
                    j += 1;
                }
                if j < b.len() && b[j] == b'.' {
                    j += 1;
                    ok = j < b.len() && ident_start(b[j]);
                    while ok && j < b.len() && ident_char(b[j]) {
                        j += 1;
                    }
                }
            }
            if ok && j < b.len() && b[j] == b'}' {
                out.push((i, j + 1, &s[i + 1..j]));
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// "mucTieu" (tham số của gói) hoặc "nd335.mucTruMoiLoi" (của gói được import).
pub(crate) fn param_by_ref<'p>(p: &'p Package, r: &str) -> Option<&'p Param> {
    match r.split_once('.') {
        Some((alias, name)) => p.imports.get(alias).and_then(|ip| ip.param(name)),
        None => p.param(r),
    }
}

/// Giá trị đang dùng của tham số như người đọc thấy ("25%", "2 day", "có" / "không").
pub fn param_text(pr: &Param) -> String {
    if pr.is_bool {
        return if pr.bool_value { "có" } else { "không" }.to_string();
    }
    pr.raw.clone()
}

fn interp_text(src: &str, p: &Package) -> String {
    let mut out = String::new();
    let mut last = 0;
    for (a, b, name) in placeholders(src) {
        out.push_str(&src[last..a]);
        match param_by_ref(p, name) {
            Some(pr) => out.push_str(&param_text(pr)),
            None => out.push_str(&src[a..b]),
        }
        last = b;
    }
    out.push_str(&src[last..]);
    out
}

fn interp_meta(m: &mut Meta, p: &Package) {
    if !m.what_src.is_empty() {
        m.what = interp_text(&m.what_src, p);
    }
    if !m.note_src.is_empty() {
        m.note = interp_text(&m.note_src, p);
    }
}

/// Thay {tham số} trong what / note của mọi khai báo bằng giá trị đang dùng (sau khi đã nhận
/// tham số truyền từ ngoài). Gói được import cũng thay lại.
pub(crate) fn interpolate(pkg: &mut Package) {
    let aliases: Vec<String> = pkg.imports.keys().cloned().collect();
    for a in aliases {
        let mut ip = pkg.imports.remove(&a).unwrap();
        interpolate(&mut ip);
        pkg.imports.insert(a, ip);
    }
    // what / note tính trên bản chỉ đọc rồi gán lại (không mượn pkg hai lần)
    let snapshot = pkg.clone();
    for x in pkg.params.iter_mut() {
        interp_meta(&mut x.meta, &snapshot);
    }
    for x in pkg.measures.iter_mut() {
        interp_meta(&mut x.meta, &snapshot);
    }
    for x in pkg.kpis.iter_mut().chain(pkg.local_kpis.iter_mut()) {
        interp_meta(&mut x.meta, &snapshot);
        x.note = x.meta.note.clone(); // KPI có trường note riêng (bản sao của meta.note), IR đọc trường này
    }
    for x in pkg.subjects.iter_mut() {
        interp_meta(&mut x.meta, &snapshot);
    }
    for ev in pkg.templates.iter_mut().chain(pkg.org.iter_mut()) {
        for pt in ev.parts.iter_mut() {
            interp_meta(&mut pt.meta, &snapshot);
        }
    }
}

impl Checker<'_> {
    /// Mọi {…} trong what / note phải là tên một tham số (REF01).
    pub(crate) fn check_interp(&mut self, text: &str, pos: &Pos, subj: &str, key: &str) {
        for (_, _, name) in placeholders(text) {
            if param_by_ref(&self.pkg, name).is_none() {
                self.errh(
                    "REF01",
                    pos.clone(),
                    subj,
                    &format!("{{{}}} trong {} không phải tên một tham số (param)", name, key),
                    "Trong what / note, {ten} được thay bằng giá trị đang dùng của tham số ten (vd {mucTieu}, {nd335.mucTruMoiLoi}).",
                );
            }
        }
    }

    /// DOC02 — what / note của một KPI ghi cứng giá trị mặc định của một tham số mà công thức hay
    /// score của KPI đó dùng.
    pub(crate) fn doc_literals(&mut self) {
        let mut ids: Vec<KpiId> = (0..self.pkg.kpis.len()).map(KpiId::Top).collect();
        // KPI lồng trong part: theo thứ tự tên như bản Go (sortedKeys(ev.locals)), từng eval
        let mut locals: Vec<(usize, String, usize)> = Vec::new(); // (thứ tự eval, tên, chỉ số)
        let evs: Vec<&crate::program::Eval> = self.pkg.templates.iter().chain(self.pkg.org.iter()).collect();
        for (ei, ev) in evs.iter().enumerate() {
            for (name, i) in &ev.locals {
                locals.push((ei, name.clone(), *i));
            }
        }
        locals.sort();
        ids.extend(locals.into_iter().map(|(_, _, i)| KpiId::Local(i)));
        for id in ids {
            let k = self.pkg.kpi_in(id);
            let (name, what, wpos, note, npos) =
                (k.name.clone(), k.meta.what_src.clone(), k.meta.what_pos.clone(), k.meta.note_src.clone(), k.meta.note_pos.clone());
            let mut exprs: Vec<Expr> = Vec::new();
            exprs.extend(k.formula.clone());
            exprs.extend(k.score_expr.clone());
            let mut params: Vec<(String, String)> = Vec::new(); // (tên hiển thị, giá trị mặc định)
            for e in &exprs {
                walk_expr(e, &mut |x| {
                    if let Some(r) = self.resolve(x) {
                        if let DeclRef::Param(pi) = r.decl {
                            let pr = &self.pkg.pkg(&r.alias).params[pi];
                            let shown = match &r.alias {
                                Some(a) => format!("{}.{}", a, pr.name),
                                None => pr.name.clone(),
                            };
                            if !pr.is_bool && !pr.def_raw.is_empty() && !params.iter().any(|(s, _)| *s == shown) {
                                params.push((shown, pr.def_raw.clone()));
                            }
                        }
                    }
                });
            }
            for (shown, lit) in params {
                for (src, pos, key) in [(&what, &wpos, "what"), (&note, &npos, "note")] {
                    if !src.is_empty() && has_literal(src, &lit) {
                        self.errh(
                            "DOC02",
                            pos.clone(),
                            &format!("kpi {}", name),
                            &format!("{} ghi cứng {}, là giá trị của tham số {} mà KPI dùng: đổi tham số thì chữ này sai", key, lit, shown),
                            &format!("Viết {{{}}} thay cho {}: chữ sẽ theo giá trị đang dùng.", shown, lit),
                        );
                    }
                }
            }
        }
    }
}

/// `lit` đứng riêng trong `s`: trước nó không là chữ số, '.' hay ','; sau nó không là chữ số
/// (như regexp `(^|[^0-9.,])lit($|[^0-9])` của bản Go).
fn has_literal(s: &str, lit: &str) -> bool {
    let b = s.as_bytes();
    let mut from = 0;
    while let Some(i) = s[from..].find(lit) {
        let a = from + i;
        let e = a + lit.len();
        let before_ok = a == 0 || !(b[a - 1].is_ascii_digit() || b[a - 1] == b'.' || b[a - 1] == b',');
        let after_ok = e >= b.len() || !b[e].is_ascii_digit();
        if before_ok && after_ok {
            return true;
        }
        from = a + 1;
        while from < s.len() && !s.is_char_boundary(from) {
            from += 1;
        }
    }
    false
}

/// Gọi f trên mọi tên (Ident, a.b) trong biểu thức.
pub(crate) fn walk_expr(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    match e {
        Expr::Ident(_) => f(e),
        Expr::Selector(x) => {
            f(e);
            walk_expr(&x.x, f);
        }
        Expr::Call(x) => {
            walk_expr(&x.fun, f);
            for a in &x.args {
                walk_expr(a, f);
            }
        }
        Expr::Binary(x) => {
            walk_expr(&x.x, f);
            walk_expr(&x.y, f);
        }
        Expr::Unary(x) => walk_expr(&x.x, f),
        Expr::Paren(x) => walk_expr(&x.x, f),
        Expr::List(x) => {
            for el in &x.elems {
                walk_expr(el, f);
            }
        }
        _ => {}
    }
}

/// from = feed("giai_ngan"): Some((tên hoặc None nếu sai dạng)) khi có gọi feed.
pub(crate) fn feed_call(e: &Expr) -> Option<Option<String>> {
    let Expr::Call(call) = e else { return None };
    let Expr::Ident(id) = &call.fun else { return None };
    if id.name != "feed" {
        return None;
    }
    if call.args.len() != 1 {
        return Some(None);
    }
    let Expr::Str(s) = &call.args[0] else { return Some(None) };
    let v = &s.value;
    let mut cs = v.chars();
    let good = matches!(cs.next(), Some(c) if c.is_ascii_lowercase()) && cs.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    Some(if good { Some(v.clone()) } else { None })
}

/// Ghi lại trường việc / thuộc tính người gói dùng (cho HOST01), giữ vị trí đầu tiên.
pub(crate) fn note_first(m: &mut BTreeMap<String, Pos>, name: &str, pos: &Pos) {
    m.entry(name.to_string()).or_insert_with(|| pos.clone());
}
