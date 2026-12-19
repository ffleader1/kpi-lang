//! Trình kiểm tra ngữ nghĩa — tương ứng `check.go`.

use crate::diag::{Diagnostics, Severity};
use crate::gofmt::{go_max, go_min, quote};
use crate::program::*;
use crate::scoring::verify_scoring;
use crate::syntax::{self, expr_string, BlockDecl, Expr, Ident, Item, Kind, Pos, Setting, StringLit};
use crate::types::{Env, EnvConst, EnvKind, TK};
use crate::units::{builtin, display_dim_of, fmt_num, pct_unit, Dim, Unit};
use std::collections::{BTreeMap, HashMap};

pub(crate) const EPS: f64 = 1e-9;

/// Kết quả tra một tên: khai báo nào, thuộc gói nào (None = gói đang kiểm tra).
#[derive(Clone, Debug)]
pub(crate) struct Res {
    pub alias: Option<String>,
    pub decl: DeclRef,
}

pub(crate) struct Checker<'o> {
    pub pkg: Package,
    pub d: Diagnostics,
    pub opt: &'o Options,
    decls: Vec<BlockDecl>,
    units: Vec<syntax::UnitDecl>,
    parms: Vec<syntax::ParamDecl>,
}

pub(crate) fn pct(v: f64) -> String {
    fmt_num(v * 100.0, 2) + "%"
}

fn title(s: &Option<StringLit>) -> String {
    s.as_ref().map(|t| t.value.clone()).unwrap_or_default()
}

fn name_of(b: &BlockDecl) -> String {
    b.name.as_ref().map(|n| n.name.clone()).unwrap_or_else(|| "_".into())
}

pub(crate) fn ident_of(e: &Expr) -> Option<&str> {
    match e {
        Expr::Ident(i) => Some(&i.name),
        _ => None,
    }
}

fn str_lit(e: &Expr) -> Option<&str> {
    match e {
        Expr::Str(s) => Some(&s.value),
        _ => None,
    }
}

pub(crate) fn freq_rank(v: &str) -> i32 {
    match v {
        "day" => 1,
        "week" => 2,
        "month" => 3,
        "quarter" => 4,
        "year" => 5,
        _ => 0,
    }
}

const RESERVED: &[&str] =
    &["tasks", "input", "value", "target", "plan", "prev", "abs", "min", "max", "mean", "clamp", "tag", "coalesce", "org", "feed", "attr", "if"];

const KPI_SETTINGS: &[&str] = &[
    "formula",
    "unit",
    "direction",
    "levels",
    "scale",
    "score",
    "target",
    "review",
    "descriptions",
    "every",
    "evidence",
    "note",
    "source",
    "what",
    "basis",
];

/// Các thuộc tính mô tả dùng chung cho kpi, measure, part, param.
const META_KEYS: &[&str] = &["what", "basis", "note"];

fn missing_meta(m: &Meta) -> &'static str {
    if m.what.is_empty() && m.basis.is_empty() {
        "chưa ghi đo gì (what) và theo văn bản nào (basis)"
    } else if m.what.is_empty() {
        "chưa ghi đo gì (what)"
    } else {
        "chưa ghi theo văn bản nào (basis)"
    }
}

fn parse_bool_param(raw: &str) -> Option<bool> {
    match raw.trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

impl<'o> Checker<'o> {
    pub fn new(opt: &'o Options) -> Self {
        Checker { pkg: Package::default(), d: Diagnostics::default(), opt, decls: Vec::new(), units: Vec::new(), parms: Vec::new() }
    }

    pub fn finish(mut self) -> (Package, Diagnostics) {
        self.d.policy = Some(self.pkg.policy.clone());
        (self.pkg, self.d)
    }

    pub fn add(&mut self, code: &str, pos: Pos, subj: &str, msg: &str, hint: &str) {
        self.d.add_with(Some(&self.pkg.policy), code, pos, subj, msg, hint);
    }

    pub fn err(&mut self, code: &str, pos: Pos, subj: &str, msg: &str) {
        self.add(code, pos, subj, msg, "");
    }

    pub fn errh(&mut self, code: &str, pos: Pos, subj: &str, msg: &str, hint: &str) {
        self.add(code, pos, subj, msg, hint);
    }

    // ───────────────────────── thu thập khai báo ─────────────────────────

    pub fn collect(&mut self, files: &[syntax::File]) {
        for f in files {
            for dcl in &f.decls {
                match dcl {
                    syntax::Decl::Unit(x) => self.units.push(x.clone()),
                    syntax::Decl::Param(x) => self.parms.push(x.clone()),
                    syntax::Decl::Block(x) => self.decls.push(x.clone()),
                }
            }
        }
    }

    fn declare(&mut self, name: &Option<Ident>, decl: DeclRef, pos: Pos, what: &str) -> bool {
        let Some(name) = name else { return false };
        if self.pkg.imports.contains_key(&name.name) {
            self.err("REF02", name.pos.clone(), "", &format!("tên '{}' trùng với tên gói đã import", name.name));
            return false;
        }
        if let Some(old) = self.pkg.names.get(&name.name) {
            let msg = format!(
                "{} '{}' trùng tên với {} đã khai báo ở {}",
                what,
                name.name,
                old.decl.kind_name(),
                crate::diag::short_pos(&old.pos)
            );
            self.err("REF02", name.pos.clone(), "", &msg);
            return false;
        }
        if RESERVED.contains(&name.name.as_str()) {
            self.err("REF02", name.pos.clone(), "", &format!("'{}' là tên dành riêng của ngôn ngữ, chọn tên khác", name.name));
            return false;
        }
        self.pkg.names.insert(name.name.clone(), Named { decl, pos });
        true
    }

    /// Đọc các thuộc tính của một khối, báo trùng (SYN05) và thuộc tính lạ (SYN04).
    fn settings(&mut self, b: &Option<syntax::Block>, owner: &str, allowed: &[&str]) -> (HashMap<String, Setting>, Vec<Item>) {
        let mut out: HashMap<String, Setting> = HashMap::new();
        let mut rest = Vec::new();
        let Some(b) = b else { return (out, rest) };
        for it in &b.items {
            let Item::Setting(s) = it else {
                rest.push(it.clone());
                continue;
            };
            if !allowed.contains(&s.name.name.as_str()) {
                self.errh(
                    "SYN04",
                    s.name.pos.clone(),
                    owner,
                    &format!("thuộc tính '{}' không dùng được trong {}", s.name.name, owner),
                    &format!("Các thuộc tính hợp lệ: {}", allowed.join(", ")),
                );
                continue;
            }
            if let Some(prev) = out.get(&s.name.name) {
                let msg = format!("'{}' đã khai báo ở dòng {}", s.name.name, prev.name.pos.line);
                self.err("SYN05", s.name.pos.clone(), owner, &msg);
                continue;
            }
            out.insert(s.name.name.clone(), s.clone());
        }
        (out, rest)
    }

    fn no_items(&mut self, rest: &[Item], owner: &str) {
        for it in rest {
            self.err("SYN04", it.start(), owner, &format!("dòng này không đặt được trong {}", owner));
        }
    }

    /// Tìm khai báo mà một tên (hoặc gói.tên) trỏ tới.
    pub(crate) fn resolve(&self, e: &Expr) -> Option<Res> {
        match e {
            Expr::Ident(x) => self.pkg.names.get(&x.name).map(|n| Res { alias: None, decl: n.decl }),
            Expr::Selector(x) => {
                if let Expr::Ident(id) = &x.x {
                    if let Some(p) = self.pkg.imports.get(&id.name) {
                        return p.names.get(&x.sel.name).map(|n| Res { alias: Some(id.name.clone()), decl: n.decl });
                    }
                }
                None
            }
            _ => None,
        }
    }

    // ───────────────────────── chạy kiểm tra ─────────────────────────

    pub fn run(&mut self) {
        // 1. đơn vị
        for u in self.units.clone() {
            for it in &u.items {
                let n = &it.name.name;
                if builtin(n).is_some() {
                    self.err("REF02", it.name.pos.clone(), "", &format!("'{}' là đơn vị có sẵn, không khai báo lại", n));
                    continue;
                }
                if self.pkg.units.has_custom(n) {
                    self.err("REF02", it.name.pos.clone(), "", &format!("đơn vị '{}' khai báo hai lần", n));
                    continue;
                }
                if let Some(t) = &it.title {
                    self.pkg.unit_titles.insert(n.clone(), t.value.clone());
                }
                let Some(v) = &it.value else {
                    self.pkg.units.declare(n);
                    continue;
                };
                let num = match v {
                    Expr::Number(x) if x.unit.is_some() && !x.percent => x,
                    _ => {
                        let msg = format!(
                            "bí danh đơn vị phải có dạng 'unit {} = <số> <đơn vị>', vd unit trieuDong = 1000000 VND",
                            n
                        );
                        self.err("SYN03", v.start(), "", &msg);
                        continue;
                    }
                };
                let ue = num.unit.as_ref().unwrap();
                match self.pkg.units.from_expr(ue) {
                    Ok(base) => self.pkg.units.alias(n, Unit::new(base.dim, base.scale * num.value, n)),
                    Err(e) => self.err("SYN03", ue.pos.clone(), "", &e),
                }
            }
        }
        // 2. khai báo tên
        let pkg_name = self.pkg.name.clone();
        for pd in self.parms.clone() {
            let Some(nm) = &pd.name else { continue };
            let p = Param {
                name: nm.name.clone(),
                title: title(&pd.title),
                pos: nm.pos.clone(),
                pkg: pkg_name.clone(),
                ..Default::default()
            };
            let idx = self.pkg.params.len();
            if self.declare(&pd.name, DeclRef::Param(idx), nm.pos.clone(), "param") {
                self.pkg.params.push(p);
            }
        }
        let mut evals = Vec::new();
        let mut policy_decl: Option<BlockDecl> = None;
        for b in self.decls.clone() {
            match b.kind {
                Kind::Measure => {
                    let m = Measure {
                        meta: Meta::default(),
                        agg: String::new(),
                        name: name_of(&b),
                        title: title(&b.title),
                        pkg: pkg_name.clone(),
                        pos: b.pos.clone(),
                        unit: Unit::default(),
                        from: None,
                        input: false,
                        feed: String::new(),
                        every: String::new(),
                        source: String::new(),
                        evidence: String::new(),
                        scope: String::new(),
                        person_only: false,
                        decl: b.clone(),
                        at: HashMap::new(),
                        used: false,
                        state: 0,
                    };
                    let idx = self.pkg.measures.len();
                    if self.declare(&b.name, DeclRef::Measure(idx), b.pos.clone(), "measure") {
                        self.pkg.measures.push(m);
                    }
                }
                Kind::Kpi => {
                    let k = Kpi::new(name_of(&b), title(&b.title), b.pos.clone(), &pkg_name, b.clone(), false);
                    if let Some(w) = &b.weight {
                        self.err("SYN04", w.start(), &format!("kpi {}", k.name), "'weight' chỉ dùng cho kpi đặt trong part");
                    }
                    let idx = self.pkg.kpis.len();
                    if self.declare(&b.name, DeclRef::Kpi(idx), b.pos.clone(), "kpi") {
                        self.pkg.kpis.push(k);
                    }
                }
                Kind::Scale => {
                    let s = Scale { name: name_of(&b), pos: b.pos.clone(), levels: Vec::new(), step: 0.0, target: 0 };
                    let idx = self.pkg.scales.len();
                    if self.declare(&b.name, DeclRef::Scale(idx), b.pos.clone(), "scale") {
                        self.pkg.scales.push(s);
                    }
                }
                Kind::Grading => {
                    let g = Grading { name: name_of(&b), pkg: pkg_name.clone(), pos: b.pos.clone(), grades: Vec::new(), limits: Vec::new() };
                    let idx = self.pkg.gradings.len();
                    if self.declare(&b.name, DeclRef::Grading(idx), b.pos.clone(), "grading") {
                        self.pkg.gradings.push(g);
                    }
                }
                Kind::Org | Kind::Template => evals.push(b),
                Kind::Doc => {
                    let dc = Doc { name: name_of(&b), title: title(&b.title), pos: b.pos.clone(), ..Default::default() };
                    let idx = self.pkg.docs.len();
                    if self.declare(&b.name, DeclRef::Doc(idx), b.pos.clone(), "doc") {
                        self.pkg.docs.push(dc);
                        self.doc(idx, &b);
                    }
                }
                Kind::Subject => {
                    let st = SubjectType { name: name_of(&b), title: title(&b.title), pos: b.pos.clone(), ..Default::default() };
                    let idx = self.pkg.subjects.len();
                    if self.declare(&b.name, DeclRef::Subject(idx), b.pos.clone(), "subject") {
                        self.pkg.subjects.push(st);
                    }
                }
                Kind::Policy => {
                    if policy_decl.is_some() {
                        self.err("REF02", b.pos.clone(), "", "chỉ được có một khối policy");
                        continue;
                    }
                    policy_decl = Some(b);
                }
                _ => {}
            }
        }
        // 3. policy trước (ảnh hưởng mức độ các luật sau)
        if let Some(b) = &policy_decl {
            self.policy(b);
        }
        // 4. tham số (có thể bị ghi đè từ ngoài)
        self.params();
        // 5. thang điểm, xếp loại
        for b in self.decls.clone() {
            match b.kind {
                Kind::Scale => {
                    if let Some(Named { decl: DeclRef::Scale(i), .. }) = self.pkg.names.get(&name_of(&b)).cloned() {
                        if self.pkg.scales[i].pos == b.pos {
                            self.scale(i, &b);
                        }
                    }
                }
                Kind::Grading => {
                    if let Some(Named { decl: DeclRef::Grading(i), .. }) = self.pkg.names.get(&name_of(&b)).cloned() {
                        if self.pkg.gradings[i].pos == b.pos {
                            self.grading(i, &b);
                        }
                    }
                }
                _ => {}
            }
        }
        // 6. measure, kpi
        for i in 0..self.pkg.measures.len() {
            self.measure_header(i);
        }
        for i in 0..self.pkg.measures.len() {
            self.measure_from(i);
        }
        for i in 0..self.pkg.kpis.len() {
            self.kpi_header(KpiId::Top(i));
        }
        for i in 0..self.pkg.kpis.len() {
            self.infer_kpi(KpiId::Top(i));
        }
        for i in 0..self.pkg.kpis.len() {
            self.kpi_scoring(KpiId::Top(i));
        }
        // 7. loại đối tượng, org, template
        for b in self.decls.clone() {
            if b.kind != Kind::Subject {
                continue;
            }
            if let Some(Named { decl: DeclRef::Subject(i), .. }) = self.pkg.names.get(&name_of(&b)).cloned() {
                if self.pkg.subjects[i].pos == b.pos {
                    self.subject(i, &b);
                }
            }
        }
        for b in &evals {
            self.eval(b);
        }
        self.template_overlap();
        self.doc_literals();
        // 8. không dùng tới
        if !self.pkg.std {
            self.unused();
        }
    }

    // ───────────────────────── policy ─────────────────────────

    fn policy(&mut self, b: &BlockDecl) {
        let allowed = [
            "weights_sum_100",
            "weights_mismatch",
            "require_source",
            "require_frequency",
            "require_target",
            "frequency_consistency",
            "unused",
            "quota",
            "require_basis",
            "qualitative_max",
            "max_kpis_per_part",
        ];
        let (set, rest) = self.settings(&b.body, "policy", &allowed);
        self.no_items(&rest, "policy");
        for k in allowed {
            let Some(s) = set.get(k) else { continue };
            match k {
                "weights_mismatch" => {
                    let v = ident_of(&s.value).unwrap_or("");
                    if v != "normalize" && v != "bonus" && v != "as_is" {
                        self.err("POL01", s.value.start(), "policy", "weights_mismatch chỉ nhận: normalize | bonus | as_is");
                        continue;
                    }
                    self.pkg.policy.weights_mismatch = v.to_string();
                }
                "qualitative_max" => {
                    let r = self.const_eval(&s.value, Some(&EnvConst { expect: Some(pct_unit()), subj: "policy".into() }));
                    match r {
                        Some((v, dim)) if dim.dimensionless() && (0.0..=1.0).contains(&v) => self.pkg.policy.qualitative_max = v,
                        _ => self.err("POL01", s.value.start(), "policy", "qualitative_max phải là phần trăm từ 0% đến 100%"),
                    }
                }
                "max_kpis_per_part" => match &s.value {
                    Expr::Number(n) if !n.percent && n.unit.is_none() && n.value >= 1.0 && n.value == n.value.trunc() => {
                        self.pkg.policy.max_kpis = n.value as usize;
                    }
                    _ => self.err("POL01", s.value.start(), "policy", "max_kpis_per_part phải là số nguyên dương"),
                },
                _ => {
                    let v = ident_of(&s.value).unwrap_or("");
                    match Severity::parse(v) {
                        Some(sev) => {
                            self.pkg.policy.sev.insert(k.to_string(), sev);
                        }
                        None => {
                            self.err("POL01", s.value.start(), "policy", &format!("{} chỉ nhận: error | warning | info | off", k));
                        }
                    }
                }
            }
        }
        if let Some(&s) = self.pkg.policy.sev.get("weights_sum_100") {
            if s != Severity::Error && self.pkg.policy.weights_mismatch.is_empty() {
                self.errh(
                    "POL01",
                    b.pos.clone(),
                    "policy",
                    &format!("hạ weights_sum_100 xuống {} nhưng chưa khai báo weights_mismatch", s.key()),
                    "Nới lỏng luật trọng số phải nói rõ phần lệch xử lý thế nào: weights_mismatch = normalize | bonus | as_is.",
                );
                self.pkg.policy.sev.remove("weights_sum_100");
            }
        }
    }

    // ───────────────────────── văn bản căn cứ & mô tả ─────────────────────────

    fn doc(&mut self, di: usize, b: &BlockDecl) {
        let subj = format!("doc {}", self.pkg.docs[di].name);
        let (set, rest) = self.settings(&b.body, &subj, &["number", "url", "note"]);
        self.no_items(&rest, &subj);
        for k in ["number", "url", "note"] {
            let Some(s) = set.get(k) else { continue };
            let Some(v) = str_lit(&s.value) else {
                self.err("TYP01", s.value.start(), &subj, &format!("{} phải là chuỗi", k));
                continue;
            };
            let d = &mut self.pkg.docs[di];
            match k {
                "number" => d.number = v.to_string(),
                "url" => d.url = v.to_string(),
                _ => d.note = v.to_string(),
            }
        }
    }

    /// Thân của một khai báo subject (v5, §18.1).
    fn subject(&mut self, i: usize, b: &BlockDecl) {
        let subj = format!("subject {}", self.pkg.subjects[i].name);
        let (set, rest) = self.settings(&b.body, &subj, &["what", "note", "kind", "map"]);
        self.no_items(&rest, &subj);
        self.pkg.subjects[i].meta = self.meta(&set, &subj);
        for k in ["kind", "map"] {
            let Some(s) = set.get(k) else { continue };
            let good = str_lit(&s.value).filter(|v| {
                let mut cs = v.chars();
                matches!(cs.next(), Some(c) if c.is_ascii_lowercase())
                    && cs.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
            });
            let Some(v) = good.map(str::to_string) else {
                self.errh(
                    "TYP02",
                    s.value.start(),
                    &subj,
                    &format!("{} phải là chuỗi chữ thường, số, '_' hoặc '-'", k),
                    "vd: kind = \"co_so_gd\", map = \"vietnam\"",
                );
                continue;
            };
            let st = &mut self.pkg.subjects[i];
            if k == "kind" { st.kind = v } else { st.map = v }
        }
    }

    /// Đọc what, note, basis từ các thuộc tính đã lấy ra.
    fn meta(&mut self, set: &HashMap<String, Setting>, subj: &str) -> Meta {
        let mut m = Meta::default();
        for k in ["what", "note"] {
            let Some(s) = set.get(k) else { continue };
            match str_lit(&s.value) {
                Some(v) => {
                    let v = v.to_string();
                    self.check_interp(&v, &s.value.start(), subj, k);
                    if k == "what" {
                        m.what = v.clone();
                        m.what_src = v;
                        m.what_pos = s.value.start();
                    } else {
                        m.note = v.clone();
                        m.note_src = v;
                        m.note_pos = s.value.start();
                    }
                }
                None => self.errh(
                    "TYP01",
                    s.value.start(),
                    subj,
                    &format!("{} phải là chuỗi", k),
                    "vd: what = \"Tỷ lệ việc xong đúng hạn trong các việc đã đến hạn\"",
                ),
            }
        }
        let Some(s) = set.get("basis") else { return m };
        let Expr::List(l) = &s.value else {
            self.errh("TYP01", s.value.start(), subj, "basis là danh sách văn bản căn cứ", "vd: basis = [KH2027(\"PL2 mục XII.15\"), CT57]");
            return m;
        };
        let hint = "vd: KH2027(\"PL2 mục XII.15\")";
        for e in &l.elems {
            let (id, at) = match e {
                Expr::Ident(x) => (x.clone(), String::new()),
                Expr::Call(x) => {
                    let fid = match &x.fun {
                        Expr::Ident(i) => Some(i.clone()),
                        _ => None,
                    };
                    let sl = if x.args.len() == 1 { str_lit(&x.args[0]).map(|s| s.to_string()) } else { None };
                    match (fid, sl) {
                        (Some(i), Some(s)) => (i, s),
                        _ => {
                            self.errh("TYP02", e.start(), subj, "mỗi căn cứ là tên một doc, có thể kèm vị trí trong văn bản", hint);
                            continue;
                        }
                    }
                }
                _ => {
                    self.errh("TYP01", e.start(), subj, "mỗi căn cứ là tên một doc, có thể kèm vị trí trong văn bản", hint);
                    continue;
                }
            };
            match self.pkg.names.get(&id.name).map(|n| n.decl) {
                Some(DeclRef::Doc(di)) => {
                    self.pkg.docs[di].used = true;
                    m.basis.push(BasisRef { doc: id.name.clone(), at });
                }
                other => {
                    let msg = match other {
                        Some(d) => format!("'{}' là {}, không phải doc", id.name, d.kind_name()),
                        None => {
                            let docs: Vec<String> = self.pkg.docs.iter().map(|d| d.name.clone()).collect();
                            format!("'{}' không phải một doc đã khai báo{}", id.name, crate::types::suggest(&id.name, &docs))
                        }
                    };
                    self.errh(
                        "REF01",
                        id.pos.clone(),
                        subj,
                        &msg,
                        "Khai báo văn bản: doc KH2027 \"Kế hoạch nhiệm vụ năm 2027 của Bộ\" { number = \"…\" }",
                    );
                }
            }
        }
        m
    }

    // ───────────────────────── tham số ─────────────────────────

    fn params(&mut self) {
        let mut by_name: HashMap<String, syntax::ParamDecl> = HashMap::new();
        for pd in &self.parms {
            if let Some(n) = &pd.name {
                by_name.insert(n.name.clone(), pd.clone());
            }
        }
        let opt_params = self.opt.params.clone();
        for (name, raw) in &opt_params {
            if let Some((alias, pname)) = name.split_once('.') {
                self.override_std(alias, pname, raw);
                continue;
            }
            if !by_name.contains_key(name) {
                let names: Vec<String> = self.pkg.params.iter().map(|p| p.name.clone()).collect();
                self.errh(
                    "PAR01",
                    Pos::file_only("(tham số)"),
                    "",
                    &format!("không có tham số '{}' trong bộ KPI", name),
                    &format!("Các tham số có: {}", names.join(", ")),
                );
            }
        }
        let tp = Pos::file_only("(tham số)");
        for i in 0..self.pkg.params.len() {
            let pname = self.pkg.params[i].name.clone();
            let pd = by_name[&pname].clone();
            if pd.body.is_some() {
                let subj = format!("param {}", pname);
                let (set, rest) = self.settings(&pd.body, &subj, META_KEYS);
                self.no_items(&rest, &subj);
                self.pkg.params[i].meta = self.meta(&set, &subj);
            }
            let Some(default) = &pd.default else { continue };
            if let Expr::Bool(bl) = default {
                let subj = format!("param {}", pname);
                {
                    let p = &mut self.pkg.params[i];
                    p.is_bool = true;
                    p.bool_value = bl.value;
                    p.raw = expr_string(default);
                }
                if let Some(range) = &pd.range {
                    self.err("PAR02", range.lo.start(), &subj, "tham số có/không (true | false) không có khoảng hợp lệ");
                }
                if let Some(raw) = opt_params.get(&pname) {
                    match parse_bool_param(raw) {
                        Some(v) => {
                            let p = &mut self.pkg.params[i];
                            p.bool_value = v;
                            p.overridden = true;
                            p.raw = raw.clone();
                        }
                        None => {
                            let msg = format!("giá trị {} không hợp lệ: tham số có/không chỉ nhận true hoặc false", quote(raw));
                            self.err("PAR02", tp.clone(), &subj, &msg);
                        }
                    }
                }
                continue;
            }
            let Some((v, dim)) = self.const_eval(default, None) else { continue };
            {
                let p = &mut self.pkg.params[i];
                p.value = v;
                p.unit = unit_for_dim(&dim, default);
                p.has_value = true;
                p.raw = expr_string(default);
                p.def_raw = p.raw.clone();
            }
            let subj = format!("param {}", pname);
            if let Some(range) = &pd.range {
                let lo = self.const_eval(&range.lo, None);
                let hi = self.const_eval(&range.hi, None);
                if let (Some((lo, dl)), Some((hi, dh))) = (lo, hi) {
                    if dl != dim || dh != dim {
                        let msg = format!("khoảng hợp lệ khác đơn vị với giá trị mặc định ({})", display_dim_of(&dim));
                        self.err("UNI03", range.lo.start(), &subj, &msg);
                    } else if lo > hi {
                        self.err("PAR02", range.lo.start(), &subj, "khoảng hợp lệ có cận dưới lớn hơn cận trên");
                    } else {
                        self.pkg.params[i].lo = Some(lo);
                        self.pkg.params[i].hi = Some(hi);
                        if v < lo - EPS || v > hi + EPS {
                            let msg = format!(
                                "giá trị mặc định {} nằm ngoài khoảng {}..{}",
                                self.pkg.params[i].raw,
                                expr_string(&range.lo),
                                expr_string(&range.hi)
                            );
                            self.err("PAR02", default.start(), &subj, &msg);
                        }
                    }
                }
            }
            if let Some(raw) = opt_params.get(&pname) {
                let (x, errs) = syntax::parse_expr(&format!("(tham số {})", pname), raw);
                if !errs.is_empty() {
                    let msg = format!("giá trị {} không đọc được: {}", quote(raw), errs[0].msg);
                    self.err("PAR02", tp.clone(), &subj, &msg);
                    continue;
                }
                let unit = self.pkg.params[i].unit.clone();
                let Some((ov, od)) = self.const_eval(&x, Some(&EnvConst { expect: Some(unit), subj: String::new() })) else { continue };
                if od != dim {
                    let msg = format!(
                        "giá trị {} có đơn vị {}, tham số cần {}",
                        quote(raw),
                        display_dim_of(&od),
                        display_dim_of(&dim)
                    );
                    self.err("UNI03", tp.clone(), &subj, &msg);
                    continue;
                }
                let p = &self.pkg.params[i];
                if let (Some(lo), Some(hi)) = (p.lo, p.hi) {
                    if ov < lo - EPS || ov > hi + EPS {
                        let r = pd.range.as_ref().unwrap();
                        let msg = format!(
                            "giá trị {} nằm ngoài khoảng cho phép {}..{}",
                            quote(raw),
                            expr_string(&r.lo),
                            expr_string(&r.hi)
                        );
                        self.err("PAR02", tp.clone(), &subj, &msg);
                        continue;
                    }
                }
                let p = &mut self.pkg.params[i];
                p.value = ov;
                p.overridden = true;
                p.raw = raw.clone();
            }
        }
    }

    /// Tham số của gói chuẩn truyền từ ngoài, vd nd335.mucTruMoiLoi=20%.
    fn override_std(&mut self, alias: &str, name: &str, raw: &str) {
        let pos = Pos::file_only("(tham số)");
        let Some(ip) = self.pkg.imports.get(alias) else {
            let msg = format!("tham số '{}.{}': chưa import gói '{}'", alias, name, alias);
            self.err("PAR01", pos, "", &msg);
            return;
        };
        let Some(pi) = ip.params.iter().rposition(|x| x.name == name) else {
            let names: Vec<String> = ip.params.iter().map(|p| p.name.clone()).collect();
            self.errh(
                "PAR01",
                pos,
                "",
                &format!("gói '{}' không có tham số '{}'", alias, name),
                &format!("Các tham số có: {}", names.join(", ")),
            );
            return;
        };
        let p = ip.params[pi].clone();
        let subj = format!("param {}.{}", alias, name);
        if p.is_bool {
            match parse_bool_param(raw) {
                Some(v) => {
                    let target = &mut self.pkg.imports.get_mut(alias).unwrap().params[pi];
                    target.bool_value = v;
                    target.overridden = true;
                    target.raw = raw.to_string();
                }
                None => {
                    let msg = format!("giá trị {} không hợp lệ: tham số có/không chỉ nhận true hoặc false", quote(raw));
                    self.err("PAR02", pos, &subj, &msg);
                }
            }
            return;
        }
        let (x, errs) = syntax::parse_expr(&format!("(tham số {}.{})", alias, name), raw);
        if !errs.is_empty() {
            let msg = format!("giá trị {} không đọc được: {}", quote(raw), errs[0].msg);
            self.err("PAR02", pos, &subj, &msg);
            return;
        }
        let Some((v, dim)) = self.const_eval(&x, Some(&EnvConst { expect: Some(p.unit.clone()), subj: String::new() })) else { return };
        if dim != p.unit.dim {
            let msg = format!(
                "giá trị {} có đơn vị {}, tham số cần {}",
                quote(raw),
                display_dim_of(&dim),
                crate::units::display_dim(&p.unit)
            );
            self.err("UNI03", pos, &subj, &msg);
            return;
        }
        if let (Some(lo), Some(hi)) = (p.lo, p.hi) {
            if v < lo - EPS || v > hi + EPS {
                self.err("PAR02", pos, &subj, &format!("giá trị {} nằm ngoài khoảng cho phép", quote(raw)));
                return;
            }
        }
        let target = &mut self.pkg.imports.get_mut(alias).unwrap().params[pi];
        target.value = v;
        target.overridden = true;
        target.raw = raw.to_string();
    }

    // ───────────────────────── scale & grading ─────────────────────────

    fn scale(&mut self, si: usize, b: &BlockDecl) {
        let subj = format!("scale {}", self.pkg.scales[si].name);
        let (set, rest) = self.settings(&b.body, &subj, &["step"]);
        let mut step = 0.05;
        if let Some(st) = set.get("step") {
            match self.const_eval(&st.value, Some(&EnvConst { expect: Some(pct_unit()), subj: subj.clone() })) {
                Some((v, dim)) if !dim.dimensionless() || v <= 0.0 => {
                    self.err("SCL01", st.value.start(), &subj, "step phải là phần trăm dương, vd 5%")
                }
                Some((v, _)) => step = v,
                None => {}
            }
        }
        let mut levels = Vec::new();
        for it in &rest {
            let Item::Level(l) = it else {
                self.errh("SYN04", it.start(), &subj, "trong scale chỉ có các dòng level và step", "vd: level \"Hoàn thành tốt\" 100%..110% target");
                continue;
            };
            let ce = EnvConst { expect: Some(pct_unit()), subj: subj.clone() };
            let lo = self.const_eval(&l.range.lo, Some(&ce));
            let hi = self.const_eval(&l.range.hi, Some(&ce));
            let (Some((lo, d1)), Some((hi, d2))) = (lo, hi) else { continue };
            if !d1.dimensionless() || !d2.dimensionless() {
                self.err("SCL01", l.pos.clone(), &subj, "khoảng điểm của level phải ghi bằng %");
                continue;
            }
            levels.push(Level { name: l.title.value.clone(), lo, hi, target: l.target, pos: l.pos.clone() });
        }
        let spos = self.pkg.scales[si].pos.clone();
        self.pkg.scales[si].step = step;
        self.pkg.scales[si].target = -1;
        if levels.len() < 2 {
            self.pkg.scales[si].levels = levels;
            self.err("SCL01", spos, &subj, "cần ít nhất 2 level");
            return;
        }
        let mut target: i64 = -1;
        for i in 0..levels.len() {
            let lv = levels[i].clone();
            if lv.lo > lv.hi + EPS {
                let msg = format!("level '{}': cận dưới {} lớn hơn cận trên {}", lv.name, pct(lv.lo), pct(lv.hi));
                self.err("SCL01", lv.pos.clone(), &subj, &msg);
            }
            for x in [lv.lo, lv.hi] {
                let r = x / step;
                if (r - r.round()).abs() > 1e-6 {
                    let msg = format!("level '{}': {} không phải bội số của step {}", lv.name, pct(x), pct(step));
                    self.err("SCL01", lv.pos.clone(), &subj, &msg);
                }
            }
            if i > 0 {
                let pv = &levels[i - 1];
                if lv.lo <= pv.hi + EPS {
                    let msg = format!("level '{}' (từ {}) chồng lên level trước (đến {})", lv.name, pct(lv.lo), pct(pv.hi));
                    self.err("SCL01", lv.pos.clone(), &subj, &msg);
                } else if lv.lo - pv.hi > step + EPS {
                    let msg = format!("hở quá một step giữa '{}' và '{}'", pv.name, lv.name);
                    self.err("SCL01", lv.pos.clone(), &subj, &msg);
                }
            }
            if lv.target {
                if target >= 0 {
                    self.err("SCL01", lv.pos.clone(), &subj, "chỉ một level được đánh dấu target");
                }
                target = i as i64;
            }
        }
        if target < 0 {
            for (i, lv) in levels.iter().enumerate() {
                if (lv.lo - 1.0).abs() < EPS {
                    target = i as i64;
                }
            }
        }
        if target < 0 {
            self.errh(
                "SCL01",
                spos,
                &subj,
                "không xác định được level 'đạt mục tiêu'",
                "Đánh dấu một level bằng từ 'target', hoặc cho một level bắt đầu ở 100%.",
            );
            target = levels.len() as i64 - 1;
        }
        self.pkg.scales[si].levels = levels;
        self.pkg.scales[si].target = target;
    }

    fn grading(&mut self, gi: usize, b: &BlockDecl) {
        let subj = format!("grading {}", self.pkg.gradings[gi].name);
        let (_, rest) = self.settings(&b.body, &subj, &[]);
        let mut grades: Vec<Grade> = Vec::new();
        let mut limits = Vec::new();
        for it in &rest {
            match it {
                Item::Grade(x) => {
                    let ce = EnvConst { expect: Some(pct_unit()), subj: subj.clone() };
                    let Some((v, dim)) = self.const_eval(&x.value, Some(&ce)) else { continue };
                    if !dim.dimensionless() {
                        self.err("SCL02", x.value.start(), &subj, "ngưỡng xếp loại ghi bằng % (thang 100 điểm: 90 điểm = 90%)");
                        continue;
                    }
                    let mut gr = Grade { name: x.title.value.clone(), from: f64::NEG_INFINITY, below: f64::INFINITY, pos: x.title.pos.clone() };
                    match x.op {
                        Kind::Geq => gr.from = v,
                        Kind::Lss => gr.below = v,
                        _ => {
                            self.errh(
                                "SCL02",
                                x.op_pos.clone(),
                                &subj,
                                "dòng xếp loại chỉ dùng '>=' (từ … trở lên) hoặc '<' (dưới …)",
                                "Mỗi loại là khoảng [cận dưới, cận dưới của loại cao hơn).",
                            );
                            continue;
                        }
                    }
                    for o in grades.clone() {
                        if o.name == gr.name {
                            self.err("SCL02", gr.pos.clone(), &subj, &format!("loại '{}' khai báo hai lần", gr.name));
                        }
                    }
                    grades.push(gr);
                }
                Item::Limit(x) => limits.push(x.clone()),
                _ => self.errh("SYN04", it.start(), &subj, "trong grading chỉ có dòng \"Tên loại\" >= x% và dòng limit", ""),
            }
        }
        let gpos = self.pkg.gradings[gi].pos.clone();
        if grades.is_empty() {
            let has_rows = rest.iter().any(|it| matches!(it, Item::Grade(_)));
            if !has_rows {
                self.err("SCL02", gpos, &subj, "chưa có loại nào");
            }
            return;
        }
        // loại '<' đứng đầu (thấp nhất), các loại '>=' theo cận dưới tăng dần
        let mut below: Vec<Grade> = Vec::new();
        let mut from: Vec<Grade> = Vec::new();
        for x in grades {
            if x.from == f64::NEG_INFINITY {
                below.push(x);
            } else {
                from.push(x);
            }
        }
        if below.len() > 1 {
            self.err("SCL02", below[1].pos.clone(), &subj, "chỉ một loại được dùng '<' (loại thấp nhất)");
        }
        for i in 0..from.len() {
            for j in i + 1..from.len() {
                if from[j].from < from[i].from {
                    from.swap(i, j);
                }
            }
        }
        for i in 1..from.len() {
            if (from[i].from - from[i - 1].from).abs() < EPS {
                let msg = format!("hai loại cùng cận dưới {}", pct(from[i].from));
                self.err("SCL02", from[i].pos.clone(), &subj, &msg);
            }
        }
        for i in 0..from.len() {
            if i + 1 < from.len() {
                from[i].below = from[i + 1].from;
            }
        }
        let mut sorted = Vec::new();
        if let Some(lo) = below.first() {
            if from.is_empty() {
                let msg = format!("không phủ điểm từ {} trở lên", pct(lo.below));
                self.err("SCL02", lo.pos.clone(), &subj, &msg);
            } else if (lo.below - from[0].from).abs() > EPS {
                let kind = if lo.below > from[0].from { "chồng lấn" } else { "bị hở" };
                let msg = format!(
                    "'{}' (dưới {}) và '{}' (từ {}) {}",
                    lo.name,
                    pct(lo.below),
                    from[0].name,
                    pct(from[0].from),
                    kind
                );
                self.errh("SCL02", from[0].pos.clone(), &subj, &msg, "Mỗi mức điểm phải thuộc đúng một loại.");
            }
            sorted.push(lo.clone());
        } else if !from.is_empty() && from[0].from > EPS {
            let msg = format!("không phủ điểm dưới {}", pct(from[0].from));
            self.errh("SCL02", from[0].pos.clone(), &subj, &msg, "Thêm một loại thấp nhất, vd \"Không hoàn thành\" < 50%");
        }
        sorted.extend(from);
        self.pkg.gradings[gi].grades = sorted;
        for l in &limits {
            let ce = EnvConst { expect: Some(pct_unit()), subj: subj.clone() };
            let Some((v, dim)) = self.const_eval(&l.ratio, Some(&ce)) else { continue };
            if !dim.dimensionless() || v < 0.0 {
                self.err("SCL02", l.ratio.start(), &subj, "tỷ lệ trong limit ghi bằng %");
                continue;
            }
            if self.pkg.gradings[gi].rank(&l.grade.value) < 0 {
                let msg = format!("limit nhắc tới loại '{}' không có trong grading", l.grade.value);
                self.err("REF01", l.grade.pos.clone(), &subj, &msg);
                continue;
            }
            if self.pkg.gradings[gi].rank(&l.of.value) < 0 {
                let msg = format!("limit nhắc tới loại '{}' không có trong grading", l.of.value);
                self.err("REF01", l.of.pos.clone(), &subj, &msg);
                continue;
            }
            self.pkg.gradings[gi].limits.push(Limit {
                grade: l.grade.value.clone(),
                of: l.of.value.clone(),
                ratio: v,
                pos: l.pos.clone(),
            });
        }
    }

    // ───────────────────────── measure ─────────────────────────

    fn measure_header(&mut self, mi: usize) {
        let b = self.pkg.measures[mi].decl.clone();
        let subj = format!("measure {}", self.pkg.measures[mi].name);
        let (set, rest) =
            self.settings(&b.body, &subj, &["from", "every", "source", "evidence", "scope", "agg", "what", "basis", "note"]);
        self.no_items(&rest, &subj);
        let meta = self.meta(&set, &subj);
        self.pkg.measures[mi].meta = meta;
        let mpos = self.pkg.measures[mi].pos.clone();
        self.pkg.measures[mi].at = set.iter().map(|(k, s)| (k.clone(), s.name.pos.clone())).collect();
        if let Some(ue) = &b.unit {
            match self.pkg.units.from_expr(ue) {
                Ok(u) => self.pkg.measures[mi].unit = u,
                Err(e) => self.err("SYN03", ue.pos.clone(), &subj, &e),
            }
        }
        let mut input = true;
        let mut from = None;
        let mut feed = String::new();
        if let Some(s) = set.get("from") {
            if ident_of(&s.value) == Some("input") {
                input = true;
            } else if let Some(f) = crate::v4::feed_call(&s.value) {
                input = false;
                match f {
                    Some(name) => feed = name,
                    None => self.errh(
                        "TYP02",
                        s.value.start(),
                        &subj,
                        "feed nhận đúng một tên nguồn viết thường, dạng chuỗi",
                        "vd: from = feed(\"giai_ngan\")",
                    ),
                }
            } else {
                input = false;
                from = Some(s.value.clone());
            }
        }
        let mut source = String::new();
        if let Some(s) = set.get("source") {
            match str_lit(&s.value) {
                Some(v) if !v.trim().is_empty() => source = v.to_string(),
                _ => self.err("TYP01", s.value.start(), &subj, "source phải là chuỗi mô tả, vd source = \"Phần mềm kế toán\""),
            }
        }
        let mut every = String::new();
        if let Some(s) = set.get("every") {
            let v = ident_of(&s.value).unwrap_or("");
            if freq_rank(v) == 0 {
                self.err("REQ02", s.value.start(), &subj, "every chỉ nhận: day | week | month | quarter | year");
            } else {
                every = v.to_string();
            }
        }
        let mut evidence = "none".to_string();
        if let Some(s) = set.get("evidence") {
            let v = ident_of(&s.value).unwrap_or("");
            if v != "required" && v != "optional" && v != "none" {
                self.err("SYN04", s.value.start(), &subj, "evidence chỉ nhận: required | optional | none");
            } else {
                evidence = v.to_string();
            }
        }
        let mut scope = "org".to_string();
        if let Some(s) = set.get("scope") {
            let v = ident_of(&s.value).unwrap_or("");
            if v != "org" && v != "person" {
                self.err("SYN04", s.value.start(), &subj, "scope chỉ nhận: org (số của cả tổ chức) | person (số của từng người)");
            } else {
                scope = v.to_string();
            }
        }
        {
            let m = &mut self.pkg.measures[mi];
            m.input = input;
            m.from = from;
            m.feed = feed.clone();
            m.source = source.clone();
            m.every = every.clone();
            m.evidence = evidence;
            m.person_only = scope == "person";
            m.scope = scope;
            m.agg = "last".into();
        }
        if let Some(s) = set.get("agg") {
            let v = ident_of(&s.value).unwrap_or("");
            if !matches!(v, "last" | "sum" | "mean" | "min" | "max") {
                self.err("SYN04", s.value.start(), &subj, "agg chỉ nhận: last (kỳ mới nhất) | sum (cộng các kỳ) | mean | min | max");
            } else if !input && feed.is_empty() {
                self.err("SYN04", s.value.start(), &subj, "agg chỉ dùng cho measure nhập tay (from = input) hoặc lấy từ feed");
            } else {
                self.pkg.measures[mi].agg = v.to_string();
            }
        }
        if input {
            if source.is_empty() {
                self.errh(
                    "REQ01",
                    mpos.clone(),
                    &subj,
                    "measure nhập tay phải có source (ai đo, lấy từ đâu)",
                    "vd: source = \"Báo cáo của Sở GD&ĐT\"",
                );
            }
            if every.is_empty() && !set.contains_key("every") {
                self.err("REQ02", mpos, &subj, "thiếu every (bao lâu đo một lần)");
            }
        }
    }

    pub(crate) fn measure_from(&mut self, mi: usize) {
        let m = &self.pkg.measures[mi];
        if m.state == 2 || m.from.is_none() {
            self.pkg.measures[mi].state = 2;
            return;
        }
        if m.state == 1 {
            return;
        }
        let from = m.from.clone().unwrap();
        let subj = format!("measure {}", m.name);
        self.pkg.measures[mi].state = 1;
        let mut en = Env::new(EnvKind::Formula, &subj);
        let t = self.type_of(&from, &mut en);
        self.pkg.measures[mi].state = 2;
        if en.person {
            self.pkg.measures[mi].person_only = true;
        }
        if t.k == TK::Bad {
            return;
        }
        if t.k != TK::Num {
            self.err("TYP01", from.start(), &subj, &format!("from phải cho ra một con số, nhưng cho ra {}", t));
            return;
        }
        let mu = self.pkg.measures[mi].unit.clone();
        if t.dim != mu.dim {
            let msg = format!("khai báo đơn vị {} nhưng from cho ra {}", mu, display_dim_of(&t.dim));
            self.errh("UNI02", from.start(), &subj, &msg, "Vd tasks.where(done).count() có đơn vị task.");
        }
    }

    // ───────────────────────── KPI ─────────────────────────

    pub(crate) fn kpi(&self, id: KpiId) -> &Kpi {
        self.pkg.kpi_in(id)
    }

    fn kpi_mut(&mut self, id: KpiId) -> &mut Kpi {
        self.pkg.kpi_in_mut(id)
    }

    fn kpi_header(&mut self, id: KpiId) {
        let b = self.kpi(id).decl.clone();
        let subj = format!("kpi {}", self.kpi(id).name);
        let (set, rest) = self.settings(&b.body, &subj, KPI_SETTINGS);
        self.no_items(&rest, &subj);
        let at: HashMap<String, Pos> = set.iter().map(|(n, s)| (n.clone(), s.value.start())).collect();
        let mut direction = String::new();
        if let Some(s) = set.get("direction") {
            let v = ident_of(&s.value).unwrap_or("");
            if v != "up" && v != "down" {
                self.err("SYN04", s.value.start(), &subj, "direction chỉ nhận: up (càng cao càng tốt) | down (càng thấp càng tốt)");
            } else {
                direction = v.to_string();
            }
        }
        let mut every = String::new();
        if let Some(s) = set.get("every") {
            let v = ident_of(&s.value).unwrap_or("");
            if freq_rank(v) == 0 {
                self.err("REQ02", s.value.start(), &subj, "every chỉ nhận: day | week | month | quarter | year");
            } else {
                every = v.to_string();
            }
        }
        let mut evidence = String::new();
        if let Some(s) = set.get("evidence") {
            let v = ident_of(&s.value).unwrap_or("");
            if v != "required" && v != "optional" && v != "none" {
                self.err("SYN04", s.value.start(), &subj, "evidence chỉ nhận: required | optional | none");
            } else {
                evidence = v.to_string();
            }
        }
        let meta = self.meta(&set, &subj);
        let note = meta.note.clone();
        let mut source = String::new();
        if let Some(s) = set.get("source") {
            match str_lit(&s.value) {
                Some(v) => source = v.to_string(),
                None => self.err("TYP01", s.value.start(), &subj, "source phải là chuỗi mô tả nguồn số liệu"),
            }
        }
        let mut descr = Vec::new();
        if let Some(s) = set.get("descriptions") {
            match &s.value {
                Expr::List(l) => {
                    for e in &l.elems {
                        match str_lit(e) {
                            Some(v) => descr.push(v.to_string()),
                            None => self.err("TYP01", e.start(), &subj, "descriptions chỉ chứa chuỗi"),
                        }
                    }
                }
                _ => self.err("TYP01", s.value.start(), &subj, "descriptions là danh sách chuỗi [\"…\", \"…\"]"),
            }
        }
        let k = self.kpi_mut(id);
        k.formula = set.get("formula").map(|s| s.value.clone());
        k.direction = direction;
        k.every = every;
        k.evidence = evidence;
        k.note = note;
        k.meta = meta;
        k.source = source;
        k.descr = descr;
        k.at = at;
        k.set = set;
    }

    /// Suy ra thứ nguyên của công thức (phát hiện tham chiếu vòng tròn).
    pub(crate) fn infer_kpi(&mut self, id: KpiId) {
        let k = self.kpi(id);
        if k.state == 2 || k.state == 1 {
            return;
        }
        let formula = k.formula.clone();
        let subj = format!("kpi {}", k.name);
        self.kpi_mut(id).state = 1;
        if let Some(f) = formula {
            let mut en = Env::new(EnvKind::Formula, &subj);
            en.kpi = Some(id);
            let t = self.type_of(&f, &mut en);
            self.kpi_mut(id).person_only = en.person;
            if t.k != TK::Bad {
                if t.k != TK::Num {
                    self.err("TYP01", f.start(), &subj, &format!("formula phải cho ra một con số, nhưng cho ra {}", t));
                } else {
                    let k = self.kpi_mut(id);
                    k.dim = t.dim;
                    k.dim_ok = true;
                }
            }
        }
        self.kpi_mut(id).state = 2;
    }

    fn kpi_scoring(&mut self, id: KpiId) {
        let subj = format!("kpi {}", self.kpi(id).name);
        let set = self.kpi(id).set.clone();
        let kpos = self.kpi(id).pos.clone();
        let has_formula = self.kpi(id).formula.is_some();
        // đơn vị hiển thị
        if self.kpi(id).dim_ok {
            let kdim = self.kpi(id).dim.clone();
            if let Some(s) = set.get("unit") {
                let Some(ue) = unit_expr_of(&s.value) else {
                    self.err("SYN03", s.value.start(), &subj, "unit là một biểu thức đơn vị, vd unit = VND/vong hoặc unit = (minute/call)");
                    return;
                };
                let u = match self.pkg.units.from_expr(&ue) {
                    Ok(u) => u,
                    Err(e) => {
                        self.err("SYN03", s.value.start(), &subj, &e);
                        return;
                    }
                };
                if u.dim != kdim {
                    let msg = format!("khai báo unit {} nhưng công thức cho ra {}", u, display_dim_of(&kdim));
                    self.errh("UNI02", s.value.start(), &subj, &msg, "Đơn vị được suy ra từ công thức; sửa công thức hoặc bỏ dòng unit.");
                    return;
                }
                self.kpi_mut(id).unit = u;
            } else if kdim.dimensionless() {
                self.kpi_mut(id).unit = pct_unit();
            } else {
                let name = kdim.to_string();
                self.kpi_mut(id).unit = Unit::new(kdim, 1.0, &name);
            }
        } else if let Some(s) = set.get("unit") {
            if !has_formula {
                self.err("SYN04", s.value.start(), &subj, "unit chỉ có nghĩa khi KPI có formula");
            }
        }
        // target
        if let Some(s) = set.get("target") {
            if ident_of(&s.value) == Some("input") {
                self.kpi_mut(id).target_input = true;
            } else if self.kpi(id).dim_ok {
                let unit = self.kpi(id).unit.clone();
                if let Some((v, dim)) = self.const_eval(&s.value, Some(&EnvConst { expect: Some(unit.clone()), subj: String::new() })) {
                    if dim != self.kpi(id).dim {
                        let msg = format!("target có đơn vị {}, KPI có đơn vị {}", display_dim_of(&dim), unit);
                        self.err("UNI03", s.value.start(), &subj, &msg);
                    } else {
                        self.kpi_mut(id).target = Some(v);
                    }
                }
            } else if !has_formula {
                self.err("SYN04", s.value.start(), &subj, "target chỉ có nghĩa khi KPI có formula");
            }
        }
        let has_levels = set.contains_key("levels");
        let has_score = set.contains_key("score");
        let has_review = set.contains_key("review");
        let modes = [has_levels, has_score, has_review].iter().filter(|b| **b).count();
        if modes == 0 {
            self.errh(
                "REQ03",
                kpos,
                &subj,
                "chưa có cách chấm điểm",
                "Thêm một trong: levels = [...] (chấm theo mức), score = <biểu thức theo value> hoặc review = { self: …, manager: … } (chấm tay).",
            );
            return;
        }
        if modes > 1 {
            self.err("SYN04", kpos, &subj, "chỉ dùng MỘT cách chấm: levels, score hoặc review");
            return;
        }
        if has_review {
            let r = self.review(&set["review"].value, &subj);
            let k = self.kpi_mut(id);
            k.mode = "review".into();
            k.scorable = r.is_some();
            k.review = r;
            return;
        }
        if !has_formula {
            self.err("REQ04", kpos, &subj, "thiếu formula (KPI chấm bằng levels/score phải có công thức)");
            return;
        }
        if !self.kpi(id).dim_ok {
            return;
        }
        if has_score {
            let se = set["score"].value.clone();
            {
                let k = self.kpi_mut(id);
                k.mode = "score".into();
                k.score_expr = Some(se.clone());
            }
            let mut en = Env::new(EnvKind::Score, &subj);
            en.kpi = Some(id);
            let t = self.type_of(&se, &mut en);
            if t.k == TK::Bad {
                return;
            }
            if t.k != TK::Num || !t.dim.dimensionless() {
                let msg = format!("score phải ra một tỷ lệ không đơn vị (vd 95%), nhưng ra {}", t);
                self.err("TYP01", se.start(), &subj, &msg);
                return;
            }
            if !en.used_value {
                self.errh(
                    "TYP01",
                    se.start(),
                    &subj,
                    "score không dùng tới value — điểm sẽ không phụ thuộc kết quả thực tế",
                    "Vd: score = min(value / target, 100%)",
                );
                return;
            }
            self.kpi_mut(id).scorable = true;
            return;
        }
        self.kpi_mut(id).mode = "levels".into();
        let scale = if let Some(s) = set.get("scale") {
            match self.resolve(&s.value) {
                Some(Res { alias, decl: DeclRef::Scale(i) }) => self.pkg.pkg(&alias).scales[i].clone(),
                _ => {
                    let msg = format!("'{}' không phải một scale đã khai báo", expr_string(&s.value));
                    self.err("REF01", s.value.start(), &subj, &msg);
                    return;
                }
            }
        } else {
            let mut all = self.pkg.scales.clone();
            if all.is_empty() {
                for p in self.pkg.imports.values() {
                    all.extend(p.scales.iter().cloned());
                }
            }
            match all.len() {
                1 => all.pop().unwrap(),
                0 => {
                    self.errh(
                        "REQ04",
                        kpos,
                        &subj,
                        "KPI chấm theo levels cần một scale, nhưng chưa có scale nào",
                        "Khai báo scale, hoặc import \"nd335\" (truyền kèm tệp của gói) và dùng scale = nd335.Muc5",
                    );
                    return;
                }
                _ => {
                    self.err("REQ04", kpos, &subj, "có nhiều scale, cần ghi rõ scale = <tên>");
                    return;
                }
            }
        };
        let nlevels = scale.levels.len();
        let (sc_name, sc_target) = (scale.name.clone(), scale.target);
        let target_level_name = if sc_target >= 0 && (sc_target as usize) < nlevels { scale.levels[sc_target as usize].name.clone() } else { String::new() };
        self.kpi_mut(id).scale = Some(scale);
        if nlevels < 2 {
            return;
        }
        if self.kpi(id).direction.is_empty() {
            self.err("REQ04", kpos, &subj, "KPI chấm theo levels cần direction = up | down");
            return;
        }
        let lv = set["levels"].value.clone();
        let Expr::List(l) = &lv else {
            self.err("TYP01", lv.start(), &subj, "levels là danh sách ngưỡng [a, b, c, d]");
            return;
        };
        let need = nlevels - 1;
        if l.elems.len() != need {
            let msg = format!(
                "có {} ngưỡng, scale {} có {} level nên cần đúng {} ngưỡng",
                l.elems.len(),
                sc_name,
                need + 1,
                need
            );
            self.err("THR01", l.lbrack.clone(), &subj, &msg);
            return;
        }
        let kunit = self.kpi(id).unit.clone();
        let kdim = self.kpi(id).dim.clone();
        let mut ok = true;
        let mut thr = Vec::new();
        let mut raw = Vec::new();
        for e in &l.elems {
            let Some((v, dim)) = self.const_eval(e, Some(&EnvConst { expect: Some(kunit.clone()), subj: subj.clone() })) else {
                ok = false;
                continue;
            };
            if dim != kdim {
                let msg = format!("ngưỡng {} có đơn vị {}, KPI có đơn vị {}", expr_string(e), display_dim_of(&dim), kunit);
                self.err("UNI03", e.start(), &subj, &msg);
                ok = false;
                continue;
            }
            thr.push(v);
            raw.push(expr_string(e));
        }
        {
            let k = self.kpi_mut(id);
            k.thresholds = thr.clone();
            k.thr_raw = raw.clone();
        }
        if !ok {
            return;
        }
        let dir = self.kpi(id).direction.clone();
        for i in 1..thr.len() {
            let (a, b) = (thr[i - 1], thr[i]);
            if (dir == "up" && b <= a) || (dir == "down" && b >= a) {
                let want = if dir == "up" { "tăng dần" } else { "giảm dần" };
                let msg = format!(
                    "direction = {} nên ngưỡng (từ mức thấp nhất đến cao nhất) phải {}, đang là [{}]",
                    dir,
                    want,
                    raw.join(", ")
                );
                self.errh("THR02", l.lbrack.clone(), &subj, &msg, "Nếu càng thấp càng tốt thì direction = down.");
                return;
            }
        }
        if let Some(t) = self.kpi(id).target {
            if sc_target > 0 {
                let want = thr[sc_target as usize - 1];
                if (t - want).abs() > 1e-9 * go_max(want.abs(), 1.0) {
                    let at = self.kpi(id).at.get("target").cloned().unwrap_or_default();
                    let msg = format!("target khác ngưỡng vào level '{}' ({})", target_level_name, raw[sc_target as usize - 1]);
                    self.err("THR03", at, &subj, &msg);
                }
            }
        }
        self.kpi_mut(id).scorable = true;
        let msg = verify_scoring(self.kpi(id));
        if !msg.is_empty() {
            self.err("SCL03", l.lbrack.clone(), &subj, &msg);
            self.kpi_mut(id).scorable = false;
        }
    }

    fn review(&mut self, e: &Expr, subj: &str) -> Option<Review> {
        let Expr::Map(m) = e else {
            self.errh("TYP01", e.start(), subj, "review có dạng { self: 30%, manager: 70% }", "");
            return None;
        };
        let mut r = Review { roles: Vec::new(), weights: BTreeMap::new(), pos: m.lbrace.clone() };
        let mut total = 0.0;
        let mut bad = false;
        for en in &m.entries {
            if !matches!(en.key.name.as_str(), "self" | "manager" | "superior") {
                self.errh(
                    "REQ05",
                    en.key.pos.clone(),
                    subj,
                    &format!("vai trò đánh giá '{}' không có", en.key.name),
                    "Các vai trò: self (tự đánh giá), manager (cấp trên trực tiếp), superior (cấp trên của tổ chức).",
                );
                bad = true;
                continue;
            }
            if r.weights.contains_key(&en.key.name) {
                self.err("SYN05", en.key.pos.clone(), subj, &format!("vai trò '{}' ghi hai lần", en.key.name));
                bad = true;
                continue;
            }
            let Some((v, dim)) = self.const_eval(&en.value, Some(&EnvConst { expect: Some(pct_unit()), subj: subj.to_string() })) else {
                bad = true;
                continue;
            };
            if !dim.dimensionless() || v < 0.0 {
                self.err("UNI03", en.value.start(), subj, "tỷ lệ của mỗi bên đánh giá ghi bằng %");
                bad = true;
                continue;
            }
            r.roles.push(en.key.name.clone());
            r.weights.insert(en.key.name.clone(), v);
            total += v;
        }
        if bad {
            return None;
        }
        if (total - 1.0).abs() > 1e-6 {
            let parts: Vec<String> = r.roles.iter().map(|role| format!("{} {}", role, pct(r.weights[role]))).collect();
            let msg = format!("tổng tỷ lệ các bên đánh giá = {} ({}), phải đúng 100%", pct(total), parts.join(" + "));
            self.err("WGT04", m.lbrace.clone(), subj, &msg);
            return None;
        }
        Some(r)
    }

    // ───────────────────────── org & template ─────────────────────────

    fn eval(&mut self, b: &BlockDecl) {
        let kind = if b.kind == Kind::Template { "template" } else { "org" };
        let mut ev = Eval {
            kind: kind.into(),
            name: name_of(b),
            title: title(&b.title),
            pkg: self.pkg.name.clone(),
            pos: b.pos.clone(),
            selector: b.selector.clone(),
            grading: None,
            parts: Vec::new(),
            capped_by: String::new(),
            watch: Vec::new(),
            locals: BTreeMap::new(),
            subject: String::new(),
        };
        if kind == "org" {
            if let Some(o) = &self.pkg.org {
                let msg = format!("chỉ được có một org (đã có '{}')", o.name);
                self.err("REF02", b.pos.clone(), "", &msg);
                return;
            }
            if !self.declare(&b.name, DeclRef::Org, b.pos.clone(), "org") {
                return;
            }
        } else {
            let idx = self.pkg.templates.len();
            if !self.declare(&b.name, DeclRef::Template(idx), b.pos.clone(), "template") {
                return;
            }
        }
        self.eval_body(&mut ev, b);
        if kind == "org" {
            self.pkg.org = Some(ev);
        } else {
            self.pkg.templates.push(ev);
        }
    }

    fn eval_body(&mut self, ev: &mut Eval, b: &BlockDecl) {
        let kind = ev.kind.clone();
        let subj = format!("{} {}", kind, ev.name);
        let allowed: &[&str] = if kind == "template" { &["grading", "watch", "subject", "capped_by"] } else { &["grading", "watch", "subject"] };
        let (set, rest) = self.settings(&b.body, &subj, allowed);
        if let Some(s) = set.get("grading") {
            match self.resolve(&s.value) {
                Some(Res { alias, decl: DeclRef::Grading(i) }) => ev.grading = Some(GradingRef { alias, idx: i }),
                _ => {
                    let msg = format!("'{}' không phải một grading đã khai báo", expr_string(&s.value));
                    self.err("REF01", s.value.start(), &subj, &msg);
                }
            }
        } else {
            self.errh("REQ04", b.pos.clone(), &subj, "thiếu grading (bảng xếp loại)", "vd: grading = nd335.XepLoai");
        }
        if let Some(s) = set.get("capped_by") {
            if ident_of(&s.value) != Some("org") {
                self.err("SYN04", s.value.start(), &subj, "capped_by chỉ nhận: org (xếp loại không cao hơn xếp loại của tổ chức)");
            } else {
                ev.capped_by = "org".into();
            }
        }
        if let Some(s) = set.get("watch") {
            self.watch(ev, &s.value, &subj);
        }
        if let Some(s) = set.get("subject") {
            match self.resolve(&s.value) {
                Some(Res { alias: None, decl: DeclRef::Subject(i) }) => {
                    self.pkg.subjects[i].used = true;
                    ev.subject = self.pkg.subjects[i].name.clone();
                }
                _ => {
                    let msg = format!("'{}' không phải một subject đã khai báo", expr_string(&s.value));
                    self.errh("REF01", s.value.start(), &subj, &msg, "Khai báo loại đối tượng: subject truong \"Trường\" { what = \"…\" }");
                }
            }
        }
        if kind == "template" {
            if let Some(sel) = &b.selector {
                let mut en = Env::new(EnvKind::Selector, &subj);
                let t = self.type_of(sel, &mut en);
                if t.k != TK::Bad && t.k != TK::Bool {
                    self.err("TYP01", sel.start(), &subj, &format!("điều kiện 'for' phải ra đúng/sai, nhưng ra {}", t));
                }
            }
        }
        let mut total_w = 0.0;
        for it in &rest {
            let pd = match it {
                Item::Block(pd) if pd.kind == Kind::Part => pd,
                _ => {
                    let extra = if kind == "template" { ", capped_by" } else { "" };
                    self.errh(
                        "SYN04",
                        it.start(),
                        &subj,
                        &format!("trong {} chỉ có grading{}, watch và các part", kind, extra),
                        "KPI đặt trong part: part ten \"Tiêu đề\" 70% { kpi … }",
                    );
                    continue;
                }
            };
            let p = self.part(ev, pd);
            for o in &ev.parts {
                if o.name == p.name {
                    self.err("REF02", pd.pos.clone(), &subj, &format!("part '{}' khai báo hai lần", p.name));
                }
            }
            total_w += p.weight;
            ev.parts.push(p);
        }
        if ev.parts.is_empty() {
            self.err("REQ04", b.pos.clone(), &subj, "chưa có part nào");
            return;
        }
        if (total_w - 1.0).abs() > 1e-6 {
            let code = if kind == "template" { "WGT03" } else { "WGT01" };
            let parts: Vec<String> = ev.parts.iter().map(|p| format!("{} {}", p.name, pct(p.weight))).collect();
            let msg = format!("tổng trọng số các part = {} ({}), phải đúng 100%", pct(total_w), parts.join(" + "));
            self.err(code, b.pos.clone(), &subj, &msg);
        }
        // tỷ trọng phần chấm tay
        let mut q = 0.0;
        for p in &ev.parts {
            if p.review.is_some() {
                q += p.weight;
                continue;
            }
            for it in &p.items {
                if self.pkg.kpi(&it.kpi).mode == "review" {
                    q += p.weight * it.weight;
                }
            }
        }
        let qmax = self.pkg.policy.qualitative_max;
        if q > qmax + 1e-6 {
            let msg = format!("phần chấm tay (review) chiếm {} tổng điểm, trần là {}", pct(q), pct(qmax));
            self.errh("QUA01", b.pos.clone(), &subj, &msg, "Đổi trần bằng policy { qualitative_max = … }.");
        }
    }

    /// Chỉ báo theo dõi của org/template — tính và hiện giá trị, không vào điểm.
    fn watch(&mut self, ev: &mut Eval, e: &Expr, subj: &str) {
        let Expr::List(l) = e else {
            self.errh("TYP01", e.start(), subj, "watch là danh sách KPI", "vd: watch = [ViecQuaHan, ViecSapDenHan]");
            return;
        };
        for x in &l.elems {
            let r = match self.resolve(x) {
                Some(Res { alias, decl: DeclRef::Kpi(i) }) => KpiRef { alias, id: KpiId::Top(i) },
                _ => {
                    let msg = format!("'{}' không phải một kpi đã khai báo", expr_string(x));
                    self.err("REF01", x.start(), subj, &msg);
                    continue;
                }
            };
            if r.alias.is_none() {
                self.kpi_mut(r.id).used = true;
            }
            let k = self.pkg.kpi(&r);
            let (kname, has_formula, person_only) = (k.name.clone(), k.formula.is_some(), k.person_only);
            if !has_formula {
                let msg = format!("kpi '{}' không có formula nên không theo dõi được", kname);
                self.err("TYP01", x.start(), subj, &msg);
                continue;
            }
            if ev.kind == "org" && person_only {
                let msg = format!("kpi '{}' dùng dữ liệu của từng người, không dùng được trong org", kname);
                self.errh("CTX01", x.start(), subj, &msg, "Đặt chỉ báo này trong watch của template.");
                continue;
            }
            if ev.watch.contains(&r) {
                self.err("REF02", x.start(), subj, &format!("kpi '{}' ghi hai lần trong watch", kname));
                continue;
            }
            ev.watch.push(r);
        }
    }

    fn part(&mut self, ev: &mut Eval, b: &BlockDecl) -> Part {
        let mut p = Part {
            meta: Meta::default(),
            name: name_of(b),
            title: title(&b.title),
            pos: b.pos.clone(),
            weight: 0.0,
            items: Vec::new(),
            score: None,
            review: None,
        };
        let subj = format!("{} {} › part {}", ev.kind, ev.name, p.name);
        if let Some(w) = &b.weight {
            if let Some((v, dim)) = self.const_eval(w, Some(&EnvConst { expect: Some(pct_unit()), subj: subj.clone() })) {
                if !dim.dimensionless() || v < 0.0 {
                    self.err("UNI03", w.start(), &subj, "trọng số của part ghi bằng %, vd 30%");
                } else {
                    p.weight = v;
                }
            }
        }
        let (set, rest) = self.settings(&b.body, &subj, &["score", "review", "what", "basis", "note"]);
        p.meta = self.meta(&set, &subj);
        for it in &rest {
            match it {
                Item::Block(x) => {
                    if x.kind != Kind::Kpi {
                        self.err("SYN04", x.pos.clone(), &subj, "trong part chỉ khai báo kpi (không lồng part)");
                        continue;
                    }
                    let name = name_of(x);
                    let k = Kpi::new(name.clone(), title(&x.title), x.pos.clone(), &self.pkg.name, x.clone(), true);
                    let npos = x.name.as_ref().map(|n| n.pos.clone()).unwrap_or_default();
                    if self.pkg.names.contains_key(&name) {
                        self.err("REF02", npos, &subj, &format!("kpi '{}' trùng tên với một khai báo cấp tệp", name));
                        continue;
                    }
                    if ev.locals.contains_key(&name) {
                        let msg = format!("kpi '{}' khai báo hai lần trong {}", name, ev.kind);
                        self.err("REF02", npos, &subj, &msg);
                        continue;
                    }
                    let li = self.pkg.local_kpis.len();
                    self.pkg.local_kpis.push(k);
                    ev.locals.insert(name, li);
                    let id = KpiId::Local(li);
                    self.kpi_header(id);
                    self.infer_kpi(id);
                    self.kpi_scoring(id);
                    self.part_item(ev, &mut p, KpiRef { alias: None, id }, x.weight.as_ref(), x.pos.clone(), &subj);
                }
                Item::Use(x) => {
                    let r = match self.resolve(&x.reference) {
                        Some(Res { alias, decl: DeclRef::Kpi(i) }) => KpiRef { alias, id: KpiId::Top(i) },
                        _ => {
                            let msg = format!("'{}' không phải một kpi đã khai báo", expr_string(&x.reference));
                            self.err("REF01", x.reference.start(), &subj, &msg);
                            continue;
                        }
                    };
                    if r.alias.is_none() {
                        self.kpi_mut(r.id).used = true;
                    }
                    self.part_item(ev, &mut p, r, x.weight.as_ref(), x.pos.clone(), &subj);
                }
                _ => self.err("SYN04", it.start(), &subj, "trong part chỉ có: score, review, kpi …, use …"),
            }
        }
        if let Some(s) = set.get("review") {
            if !p.items.is_empty() {
                self.err("SYN04", s.name.pos.clone(), &subj, "part chấm tay (review) thì không chứa KPI; tách KPI sang part khác");
            } else {
                p.review = self.review(&s.value, &subj);
                let r = p.review.clone();
                self.check_roles(&ev.kind, r.as_ref(), s.value.start(), &subj);
            }
        }
        if let Some(s) = set.get("score") {
            if p.review.is_some() {
                self.err("SYN04", s.name.pos.clone(), &subj, "part chấm tay (review) không có score");
            } else {
                p.score = Some(s.value.clone());
                let mut en = Env::new(EnvKind::Part, &subj);
                en.part_items = p.items.iter().map(|it| self.pkg.kpi(&it.kpi).name.clone()).collect();
                let t = self.type_of(&s.value, &mut en);
                if t.k != TK::Bad && (t.k != TK::Num || !t.dim.dimensionless()) {
                    let msg = format!("score của part phải ra tỷ lệ không đơn vị, nhưng ra {}", t);
                    self.err("TYP01", s.value.start(), &subj, &msg);
                }
            }
        }
        if p.review.is_none() && p.items.is_empty() && !set.contains_key("review") {
            self.errh("REQ03", b.pos.clone(), &subj, "part trống: không có KPI và không có review", "");
        }
        // trọng số KPI trong part
        if !p.items.is_empty() {
            let mut kinds: Vec<&str> = Vec::new();
            for it in &p.items {
                if it.kind != "equal" && !kinds.contains(&it.kind.as_str()) {
                    kinds.push(it.kind.as_str());
                }
            }
            let has_pct = kinds.contains(&"pct");
            let has_equal = p.items.iter().any(|it| it.kind == "equal");
            if kinds.len() > 1 || (has_pct && has_equal) {
                self.err(
                    "WGT05",
                    b.pos.clone(),
                    &subj,
                    "trộn điểm quan trọng (weight 1..3) với trọng số % (hoặc có KPI thiếu weight) — chỉ dùng một kiểu",
                );
            } else if has_pct {
                let mut tot = 0.0;
                for it in p.items.iter_mut() {
                    tot += it.value;
                    it.weight = it.value;
                }
                if (tot - 1.0).abs() > 1e-6 {
                    let hint = mismatch_hint(&self.pkg.policy);
                    self.errh("WGT02", b.pos.clone(), &subj, &format!("tổng trọng số các KPI = {}, phải đúng 100%", pct(tot)), &hint);
                    if self.pkg.policy.weights_mismatch == "normalize" && tot > 0.0 {
                        for it in p.items.iter_mut() {
                            it.weight = it.value / tot;
                        }
                    }
                }
            } else {
                let mut tot = 0.0;
                for it in p.items.iter_mut() {
                    if it.kind == "equal" {
                        it.value = 1.0;
                    }
                    tot += it.value;
                }
                for it in p.items.iter_mut() {
                    it.weight = it.value / tot;
                }
            }
            let maxk = self.pkg.policy.max_kpis;
            if p.items.len() > maxk {
                let mut mw = 1.0f64;
                for it in &p.items {
                    mw = go_min(mw, it.weight);
                }
                let msg = format!("{} KPI (> {}); KPI nhẹ nhất chỉ chiếm {} của part", p.items.len(), maxk, pct(mw));
                self.errh("WGT06", b.pos.clone(), &subj, &msg, "Giữ ít KPI quan trọng; phần còn lại theo dõi riêng, không chấm điểm.");
            }
        }
        p
    }

    fn part_item(&mut self, ev: &Eval, p: &mut Part, k: KpiRef, w: Option<&Expr>, pos: Pos, subj: &str) {
        let kname = self.pkg.kpi(&k).name.clone();
        if p.items.iter().any(|it| it.kpi == k) {
            self.err("REF02", pos, subj, &format!("kpi '{}' xuất hiện hai lần trong part", kname));
            return;
        }
        let mut it = PartItem { kpi: k.clone(), kind: "equal".into(), value: 0.0, weight: 0.0, pos: pos.clone() };
        if let Some(w) = w {
            match w {
                Expr::Number(n) if !n.percent && n.unit.is_none() => {
                    it.kind = "points".into();
                    it.value = n.value;
                    if n.value != 1.0 && n.value != 2.0 && n.value != 3.0 {
                        let msg = format!(
                            "điểm quan trọng phải là 1, 2 hoặc 3 (đang là {}); muốn dùng tỷ lệ thì ghi %",
                            n.raw
                        );
                        self.err("WGT05", w.start(), subj, &msg);
                    }
                }
                _ => {
                    if let Some((v, dim)) = self.const_eval(w, None) {
                        if !dim.dimensionless() || v < 0.0 {
                            self.err("UNI03", w.start(), subj, "weight ghi bằng điểm 1..3 hoặc %");
                        }
                        it.kind = "pct".into();
                        it.value = v;
                    }
                }
            }
        }
        let kk = self.pkg.kpi(&k);
        let (person_only, review) = (kk.person_only, kk.review.clone());
        if ev.kind == "org" && person_only {
            let msg = format!(
                "kpi '{}' dùng dữ liệu của từng người (isOwner/isParticipant/isManaged hoặc measure scope = person), không dùng được trong org",
                kname
            );
            self.errh("CTX01", pos.clone(), subj, &msg, "Đặt KPI này trong template, hoặc bỏ các điều kiện theo người.");
        }
        if let Some(r) = &review {
            self.check_roles(&ev.kind, Some(r), pos, subj);
        }
        p.items.push(it);
    }

    fn check_roles(&mut self, ev_kind: &str, r: Option<&Review>, pos: Pos, subj: &str) {
        let Some(r) = r else { return };
        for role in &r.roles {
            if ev_kind == "org" && role == "manager" {
                self.errh(
                    "REQ05",
                    pos.clone(),
                    subj,
                    "org không có 'manager'; tổ chức do 'superior' (cấp trên) và 'self' đánh giá",
                    "",
                );
            }
        }
    }

    // ───────────────────────── template chồng nhau ─────────────────────────

    fn template_overlap(&mut self) {
        let ts: Vec<(String, Pos, Option<Expr>)> =
            self.pkg.templates.iter().map(|t| (t.name.clone(), t.pos.clone(), t.selector.clone())).collect();
        for i in 0..ts.len() {
            let Some(a) = ts[i].2.as_ref().and_then(titles_of) else { continue };
            for j in i + 1..ts.len() {
                let Some(b) = ts[j].2.as_ref().and_then(titles_of) else { continue };
                if let Some(t) = a.iter().find(|t| b.contains(t)) {
                    let msg = format!("chức danh \"{}\" khớp cả template '{}' lẫn '{}'", t, ts[i].0, ts[j].0);
                    self.errh("TPL01", ts[j].1.clone(), &format!("template {}", ts[j].0), &msg, "Mỗi người chỉ được đánh giá theo một template.");
                }
            }
        }
    }

    // ───────────────────────── không dùng tới ─────────────────────────

    fn unused(&mut self) {
        let params: Vec<(bool, Pos, String)> = self.pkg.params.iter().map(|p| (p.used, p.pos.clone(), p.name.clone())).collect();
        for (used, pos, name) in params {
            if !used {
                self.err("USE01", pos, &format!("param {}", name), "khai báo nhưng không dùng tới");
            }
        }
        let ms: Vec<(bool, Pos, String)> = self.pkg.measures.iter().map(|p| (p.used, p.pos.clone(), p.name.clone())).collect();
        for (used, pos, name) in ms {
            if !used {
                self.err("USE01", pos, &format!("measure {}", name), "khai báo nhưng không KPI nào dùng");
            }
        }
        let ks: Vec<(bool, Pos, String)> = self.pkg.kpis.iter().map(|p| (p.used, p.pos.clone(), p.name.clone())).collect();
        for (used, pos, name) in ks {
            if !used {
                let msg = format!("khai báo nhưng không được dùng trong org/template nào (dùng: use {})", name);
                self.err("USE01", pos, &format!("kpi {}", name), &msg);
            }
        }
        let ds: Vec<(bool, Pos, String)> = self.pkg.docs.iter().map(|d| (d.used, d.pos.clone(), d.name.clone())).collect();
        for (used, pos, name) in ds {
            if !used {
                self.err("USE01", pos, &format!("doc {}", name), "khai báo nhưng không nơi nào lấy làm căn cứ (basis)");
            }
        }
        let ss: Vec<(bool, Pos, String)> = self.pkg.subjects.iter().map(|s| (s.used, s.pos.clone(), s.name.clone())).collect();
        for (used, pos, name) in ss {
            if !used {
                let msg = format!("khai báo nhưng không org/template nào ghi subject = {}", name);
                self.err("USE01", pos, &format!("subject {}", name), &msg);
            }
        }
        // thiếu mô tả / căn cứ (policy require_basis)
        for id in self.all_kpis() {
            let k = self.kpi(id);
            if (k.used || k.local) && (k.meta.what.is_empty() || k.meta.basis.is_empty()) {
                let (pos, subj, msg) = (k.pos.clone(), format!("kpi {}", k.name), missing_meta(&k.meta));
                self.errh(
                    "DOC01",
                    pos,
                    &subj,
                    msg,
                    "Thêm what = \"…\" (đo gì, viết cho người đọc) và basis = [Doc(\"vị trí\")] (theo văn bản nào).",
                );
            }
        }
        let ms: Vec<(Pos, String, &'static str)> = self
            .pkg
            .measures
            .iter()
            .filter(|m| m.used && (m.meta.what.is_empty() || m.meta.basis.is_empty()))
            .map(|m| (m.pos.clone(), m.name.clone(), missing_meta(&m.meta)))
            .collect();
        for (pos, name, msg) in ms {
            self.errh("DOC01", pos, &format!("measure {}", name), msg, "Thêm what = \"…\" và basis = [Doc(\"vị trí\")].");
        }
        // tần suất
        for id in self.all_kpis() {
            let k = self.kpi(id);
            let (Some(formula), false) = (k.formula.clone(), k.every.is_empty()) else { continue };
            let (kname, kevery) = (k.name.clone(), k.every.clone());
            let kat = k.at.get("every").cloned().unwrap_or_default();
            let mut visit: Vec<(Option<String>, usize)> = Vec::new();
            let mut found = Vec::new();
            inspect(&formula, &mut |n| {
                if let Some(Res { alias, decl: DeclRef::Measure(mi) }) = self.resolve(n) {
                    if !visit.contains(&(alias.clone(), mi)) {
                        visit.push((alias.clone(), mi));
                        let m = &self.pkg.pkg(&alias).measures[mi];
                        if !m.every.is_empty() && freq_rank(&kevery) < freq_rank(&m.every) {
                            found.push(format!("đo mỗi {} nhưng measure '{}' chỉ có số liệu mỗi {}", kevery, m.name, m.every));
                        }
                    }
                }
            });
            for msg in found {
                self.errh("FRQ01", kat.clone(), &format!("kpi {}", kname), &msg, "");
            }
        }
    }

    fn all_kpis(&self) -> Vec<KpiId> {
        let mut out: Vec<KpiId> = (0..self.pkg.kpis.len()).map(KpiId::Top).collect();
        let mut evs: Vec<&Eval> = self.pkg.templates.iter().collect();
        if let Some(o) = &self.pkg.org {
            evs.push(o);
        }
        for ev in evs {
            for &li in ev.locals.values() {
                out.push(KpiId::Local(li));
            }
        }
        out
    }
}

fn mismatch_hint(p: &Policy) -> String {
    match p.weights_mismatch.as_str() {
        "normalize" => "policy weights_mismatch = normalize: trọng số được chia lại theo tổng thực tế.".into(),
        "bonus" | "as_is" => format!("policy weights_mismatch = {}: giữ nguyên trọng số, phần vượt 100% là điểm cộng.", p.weights_mismatch),
        _ => String::new(),
    }
}

pub(crate) fn unit_for_dim(d: &Dim, src: &Expr) -> Unit {
    if let Expr::Number(n) = src {
        if n.percent {
            return pct_unit();
        }
    }
    if d.dimensionless() {
        return builtin("1").unwrap();
    }
    Unit::new(d.clone(), 1.0, &d.to_string())
}

fn unit_expr_of(e: &Expr) -> Option<syntax::UnitExpr> {
    use syntax::{UnitExpr, UnitTerm};
    match e {
        Expr::Ident(x) => Some(UnitExpr { pos: x.pos.clone(), terms: vec![UnitTerm { pos: x.pos.clone(), name: x.name.clone(), pow: 1 }] }),
        Expr::Paren(x) => unit_expr_of(&x.x),
        Expr::Binary(x) => {
            if x.op != Kind::Quo && x.op != Kind::Mul {
                return None;
            }
            let l = unit_expr_of(&x.x)?;
            let r = unit_expr_of(&x.y)?;
            let mut out = UnitExpr { pos: l.pos.clone(), terms: l.terms.clone() };
            for mut t in r.terms {
                if x.op == Kind::Quo {
                    t.pow = -t.pow;
                }
                out.terms.push(t);
            }
            Some(out)
        }
        Expr::Number(x) if x.raw == "1" && x.unit.is_none() && !x.percent => {
            Some(UnitExpr { pos: x.pos.clone(), terms: vec![UnitTerm { pos: x.pos.clone(), name: "1".into(), pow: 1 }] })
        }
        _ => None,
    }
}

/// Các chức danh trong điều kiện `title == "…"` / `title in [...]` (theo thứ tự viết, không trùng).
fn titles_of(e: &Expr) -> Option<Vec<String>> {
    match e {
        Expr::Paren(x) => titles_of(&x.x),
        Expr::Binary(x) => {
            match &x.x {
                Expr::Ident(l) if l.name == "title" => {}
                _ => return None,
            }
            let mut out: Vec<String> = Vec::new();
            match x.op {
                Kind::Eql => out.push(str_lit(&x.y)?.to_string()),
                Kind::In => {
                    let Expr::List(l) = &x.y else { return None };
                    for e in &l.elems {
                        let s = str_lit(e)?.to_string();
                        if !out.contains(&s) {
                            out.push(s);
                        }
                    }
                }
                _ => return None,
            }
            Some(out)
        }
        _ => None,
    }
}

/// Duyệt mọi nút con của biểu thức.
pub(crate) fn inspect(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    f(e);
    match e {
        Expr::Unary(x) => inspect(&x.x, f),
        Expr::Binary(x) => {
            inspect(&x.x, f);
            inspect(&x.y, f);
        }
        Expr::Call(x) => {
            inspect(&x.fun, f);
            for a in &x.args {
                inspect(a, f);
            }
        }
        Expr::Selector(x) => inspect(&x.x, f),
        Expr::Paren(x) => inspect(&x.x, f),
        Expr::List(x) => {
            for a in &x.elems {
                inspect(a, f);
            }
        }
        Expr::Map(x) => {
            for en in &x.entries {
                inspect(&en.value, f);
            }
        }
        Expr::Range(x) => {
            inspect(&x.lo, f);
            inspect(&x.hi, f);
        }
        _ => {}
    }
}
