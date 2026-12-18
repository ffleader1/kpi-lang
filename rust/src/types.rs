//! Kiểu, ngữ cảnh và giá trị hằng của biểu thức — tương ứng `types.go`.

use crate::check::{Checker, Res};
use crate::gofmt::to_lower;
use crate::program::{DeclRef, KpiId};
use crate::syntax::{expr_string, BinaryExpr, CallExpr, Expr, Ident, Kind};
use crate::units::{builtin, builtin_names, Dim, Unit};
use std::fmt;

/// Loại giá trị trong biểu thức.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TK {
    /// đã có lỗi, không báo thêm
    Bad,
    Num,
    Bool,
    Str,
    Tasks,
    List,
    /// { khóa: giá trị } (chỉ có trong review; giữ cho đủ như bản Go)
    #[allow(dead_code)]
    Map,
}

/// Kiểu của một biểu thức.
#[derive(Clone, Debug)]
pub struct Type {
    pub k: TK,
    pub dim: Dim,
    pub elem: Option<Box<Type>>,
}

impl Type {
    fn of(k: TK) -> Type {
        Type { k, dim: Dim::default(), elem: None }
    }
    pub(crate) fn num(d: Dim) -> Type {
        Type { k: TK::Num, dim: d, elem: None }
    }
    fn bad() -> Type {
        Type::of(TK::Bad)
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.k {
            TK::Num => {
                if self.dim.dimensionless() {
                    f.write_str("số (không đơn vị)")
                } else {
                    write!(f, "số có đơn vị {}", self.dim)
                }
            }
            TK::Bool => f.write_str("giá trị đúng/sai"),
            TK::Str => f.write_str("chuỗi"),
            TK::Tasks => f.write_str("tập việc"),
            TK::List => match &self.elem {
                Some(e) => write!(f, "danh sách {}", e),
                None => f.write_str("danh sách"),
            },
            TK::Map => f.write_str("{ khóa: giá trị }"),
            TK::Bad => f.write_str("?"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EnvKind {
    /// formula của kpi, from của measure
    Formula,
    /// score của kpi: value, target
    Score,
    /// score của part: tên các KPI trong part
    Part,
    /// điều kiện for của template: trường của người
    Selector,
}

#[derive(Clone, Debug)]
pub(crate) struct Env {
    pub kind: EnvKind,
    pub subj: String,
    pub kpi: Option<KpiId>,
    pub part_items: Vec<String>,
    /// đang ở trong tasks.where(...)/sum(...): tên trường của việc
    pub row: bool,
    /// có dùng dữ liệu theo người
    pub person: bool,
    pub used_value: bool,
}

impl Env {
    pub fn new(kind: EnvKind, subj: &str) -> Env {
        Env { kind, subj: subj.to_string(), kpi: None, part_items: Vec::new(), row: false, person: false, used_value: false }
    }
}

pub(crate) struct EnvConst {
    /// đơn vị mặc định cho số trơn (ngưỡng, target…)
    pub expect: Option<Unit>,
    pub subj: String,
}

/// Trường của một việc (trong tasks.where(...), tasks.sum(...) …).
pub(crate) fn task_field(n: &str) -> Option<Type> {
    Some(match n {
        "done" | "tagged" | "proof" | "open" | "cancelled" | "paused" | "onTime" | "late" | "overdue" | "key" | "isOwner" | "isParticipant"
        | "isManaged" => Type::of(TK::Bool),
        "type" | "group" | "unit" | "status" | "code" => Type::of(TK::Str),
        "errors" | "delays" | "weight" => Type::num(Dim::default()),
        "daysLate" => Type::num(Dim::one("time")),
        _ => return None,
    })
}

const TASK_FIELDS: &[&str] = &[
    "done", "tagged", "proof", "open", "cancelled", "paused", "onTime", "late", "overdue", "key", "isOwner", "isParticipant", "isManaged", "type",
    "group", "unit", "status", "code", "errors", "delays", "weight", "daysLate",
];

fn person_task_field(n: &str) -> bool {
    matches!(n, "isOwner" | "isParticipant" | "isManaged")
}

const PERSON_FIELDS: &[&str] = &["id", "name", "title", "unit", "scope", "kind"];

fn builtin_func(n: &str) -> Option<&'static str> {
    Some(match n {
        "plan" => "plan(m): giá trị kế hoạch của measure m",
        "prev" => "prev(m): giá trị kỳ trước của measure m",
        "abs" => "abs(x)",
        "min" => "min(a, b, …)",
        "max" => "max(a, b, …)",
        "mean" => "mean(a, b, …): trung bình cộng",
        "clamp" => "clamp(x, thấp, cao)",
        "tag" => "tag(\"NQ57\"): việc có gắn tag này không",
        "coalesce" => "coalesce(a, b, …): giá trị đầu tiên tính được (bỏ qua giá trị thiếu số liệu)",
        "attr" => "attr(\"khoi\"): thuộc tính của người (chỉ trong for của template)",
        "if" => "if(điều kiện, a, b): a nếu điều kiện đúng, không thì b",
        "feed" => "feed(\"giai_ngan\"): nguồn số liệu tự động (chỉ dùng làm from của measure)",
        _ => return None,
    })
}

const FUNC_NAMES: &[&str] = &["abs", "attr", "clamp", "coalesce", "feed", "if", "max", "mean", "min", "plan", "prev", "tag"];

fn task_method(n: &str) -> Option<&'static str> {
    Some(match n {
        "where" => "where(điều kiện)",
        "count" => "count()",
        "sum" => "sum(biểu thức)",
        "mean" => "mean(biểu thức)",
        "min" => "min(biểu thức)",
        "max" => "max(biểu thức)",
        _ => return None,
    })
}

const METHOD_NAMES: &[&str] = &["count", "max", "mean", "min", "sum", "where"];

impl Checker<'_> {
    pub(crate) fn type_of(&mut self, e: &Expr, en: &mut Env) -> Type {
        match e {
            Expr::Number(x) => {
                if x.percent {
                    return Type::num(Dim::default());
                }
                if let Some(u) = &x.unit {
                    return match self.pkg.units.from_expr(u) {
                        Ok(u) => Type::num(u.dim),
                        Err(msg) => {
                            self.err("SYN03", u.pos.clone(), &en.subj.clone(), &msg);
                            Type::bad()
                        }
                    };
                }
                Type::num(Dim::default())
            }
            Expr::Str(_) => Type::of(TK::Str),
            Expr::Bool(_) => Type::of(TK::Bool),
            Expr::Paren(x) => self.type_of(&x.x, en),
            Expr::Ident(x) => self.ident_type(x, en),
            Expr::Selector(x) => {
                if let Some(r) = self.resolve(e) {
                    return self.decl_type(r, e, en);
                }
                if let Expr::Ident(id) = &x.x {
                    if let Some(p) = self.pkg.imports.get(&id.name) {
                        let mut keys: Vec<String> = p.names.keys().cloned().collect();
                        keys.sort();
                        let msg = format!("gói '{}' không có '{}'{}", id.name, x.sel.name, suggest(&x.sel.name, &keys));
                        self.err("REF01", x.sel.pos.clone(), &en.subj.clone(), &msg);
                        return Type::bad();
                    }
                }
                let t = self.type_of(&x.x, en);
                let subj = en.subj.clone();
                if t.k == TK::Tasks {
                    if let Some(doc) = task_method(&x.sel.name) {
                        let msg = format!("'{}' là phương thức, cần gọi kèm (): {}", x.sel.name, doc);
                        self.err("TYP02", x.sel.pos.clone(), &subj, &msg);
                    } else {
                        let msg = format!("tập việc không có '{}' (có: where, count, sum, mean, min, max)", x.sel.name);
                        self.err("REF01", x.sel.pos.clone(), &subj, &msg);
                    }
                    return Type::bad();
                }
                if t.k != TK::Bad {
                    self.err("TYP01", x.sel.pos.clone(), &subj, &format!("không dùng được '.{}' trên {}", x.sel.name, t));
                }
                Type::bad()
            }
            Expr::Call(x) => self.call_type(x, en),
            Expr::Unary(x) => {
                let t = self.type_of(&x.x, en);
                if t.k == TK::Bad {
                    return t;
                }
                let subj = en.subj.clone();
                if x.op == Kind::Sub {
                    if t.k != TK::Num {
                        self.err("TYP01", x.op_pos.clone(), &subj, &format!("dấu '-' cần một số, nhưng gặp {}", t));
                        return Type::bad();
                    }
                    return t;
                }
                if t.k != TK::Bool {
                    self.err("TYP01", x.op_pos.clone(), &subj, &format!("dấu '!' (phủ định) cần giá trị đúng/sai, nhưng gặp {}", t));
                    return Type::bad();
                }
                Type::of(TK::Bool)
            }
            Expr::Binary(x) => self.binary_type(x, en),
            Expr::List(x) => {
                let mut elem: Option<Type> = None;
                for el in &x.elems {
                    let t = self.type_of(el, en);
                    if t.k == TK::Bad {
                        return Type::bad();
                    }
                    match &elem {
                        None => elem = Some(t),
                        Some(prev) => {
                            if prev.k != t.k || (t.k == TK::Num && prev.dim != t.dim) {
                                let msg = format!("các phần tử của danh sách phải cùng kiểu ({} và {})", prev, t);
                                self.err("TYP01", el.start(), &en.subj.clone(), &msg);
                                return Type::bad();
                            }
                        }
                    }
                }
                Type { k: TK::List, dim: Dim::default(), elem: elem.map(Box::new) }
            }
            Expr::Map(x) => {
                self.err("TYP01", x.lbrace.clone(), &en.subj.clone(), "{ … } chỉ dùng cho review, không dùng trong biểu thức");
                Type::bad()
            }
            Expr::Range(x) => {
                self.err("TYP01", x.start(), &en.subj.clone(), "khoảng a..b chỉ dùng trong param và level");
                Type::bad()
            }
        }
    }

    fn ident_type(&mut self, x: &Ident, en: &mut Env) -> Type {
        let n = x.name.as_str();
        if n == "_" {
            return Type::bad(); // chỗ parser đã báo lỗi
        }
        let subj = en.subj.clone();
        if en.row {
            if let Some(t) = task_field(n) {
                if person_task_field(n) {
                    en.person = true;
                }
                crate::v4::note_first(&mut self.pkg.used_fields, n, &x.pos);
                return t;
            }
        }
        match en.kind {
            EnvKind::Selector => {
                if PERSON_FIELDS.contains(&n) {
                    return Type::of(TK::Str);
                }
            }
            EnvKind::Score => {
                let kid = en.kpi.expect("env score có kpi");
                match n {
                    "value" => {
                        en.used_value = true;
                        return Type::num(self.kpi(kid).dim.clone());
                    }
                    "target" => {
                        let k = self.kpi(kid);
                        if k.target.is_none() && !k.target_input {
                            self.errh(
                                "REF01",
                                x.pos.clone(),
                                &subj,
                                "score dùng 'target' nhưng KPI chưa khai báo target",
                                "Thêm target = <giá trị> hoặc target = input (mỗi người một mục tiêu, nhập trong số liệu).",
                            );
                            return Type::bad();
                        }
                        return Type::num(k.dim.clone());
                    }
                    _ => {}
                }
            }
            EnvKind::Part => {
                if en.part_items.iter().any(|it| it == n) {
                    return Type::num(Dim::default());
                }
            }
            EnvKind::Formula => {
                if n == "tasks" {
                    if en.row {
                        self.err("CTX01", x.pos.clone(), &subj, "không lồng 'tasks' bên trong where/sum/mean của chính nó");
                        return Type::bad();
                    }
                    return Type::of(TK::Tasks);
                }
            }
        }
        if n == "input" {
            self.err("CTX01", x.pos.clone(), &subj, "'input' chỉ dùng ở 'from = input' (measure nhập tay) hoặc 'target = input'");
            return Type::bad();
        }
        if task_field(n).is_some() && !en.row {
            let msg = format!(
                "'{}' là trường của một việc, chỉ dùng bên trong tasks.where(…), tasks.sum(…), tasks.mean(…)",
                n
            );
            self.errh("CTX01", x.pos.clone(), &subj, &msg, "");
            return Type::bad();
        }
        if let Some(named) = self.pkg.names.get(n) {
            let r = Res { alias: None, decl: named.decl };
            return self.decl_type(r, &Expr::Ident(x.clone()), en);
        }
        if let Some(doc) = builtin_func(n) {
            self.err("TYP02", x.pos.clone(), &subj, &format!("'{}' là hàm, cần gọi kèm (): {}", n, doc));
            return Type::bad();
        }
        if self.pkg.units.atom(n).is_some() {
            self.errh(
                "SYN03",
                x.pos.clone(),
                &subj,
                &format!("'{}' là tên đơn vị, không đứng một mình trong biểu thức", n),
                "Đại lượng có đơn vị ghép viết trong ngoặc ngay sau số, vd 80000 (VND/employee), 5 (km/hour).",
            );
            return Type::bad();
        }
        let cands = self.candidates(en);
        let msg = format!("'{}' chưa được khai báo{}", n, suggest(n, &cands));
        self.errh("REF01", x.pos.clone(), &subj, &msg, context_hint(en));
        Type::bad()
    }

    fn candidates(&self, en: &Env) -> Vec<String> {
        let mut out: Vec<String> = self.pkg.names.keys().cloned().collect();
        if en.row {
            out.extend(TASK_FIELDS.iter().map(|s| s.to_string()));
        }
        match en.kind {
            EnvKind::Selector => out.extend(PERSON_FIELDS.iter().map(|s| s.to_string())),
            EnvKind::Score => out.extend(["value".to_string(), "target".to_string()]),
            EnvKind::Part => out.extend(en.part_items.iter().cloned()),
            EnvKind::Formula => out.push("tasks".into()),
        }
        out.sort();
        out
    }

    pub(crate) fn decl_type(&mut self, r: Res, at: &Expr, en: &mut Env) -> Type {
        let subj = en.subj.clone();
        let local = r.alias.is_none();
        match r.decl {
            DeclRef::Param(i) => {
                if local {
                    self.pkg.params[i].used = true;
                }
                if self.pkg.pkg(&r.alias).params[i].is_bool {
                    return Type::of(TK::Bool);
                }
                Type::num(self.pkg.pkg(&r.alias).params[i].unit.dim.clone())
            }
            DeclRef::Measure(i) => {
                let name = self.pkg.pkg(&r.alias).measures[i].name.clone();
                if en.kind != EnvKind::Formula || en.row {
                    let msg = format!("measure '{}' chỉ dùng trong formula của kpi hoặc from của measure", name);
                    self.err("CTX01", at.start(), &subj, &msg);
                    return Type::bad();
                }
                if local {
                    self.pkg.measures[i].used = true;
                    let m = &self.pkg.measures[i];
                    if m.from.is_some() && m.state != 2 {
                        if m.state == 1 {
                            self.err("REF03", at.start(), &subj, &format!("tham chiếu vòng tròn qua measure '{}'", name));
                            return Type::bad();
                        }
                        self.measure_from(i);
                    }
                }
                let m = &self.pkg.pkg(&r.alias).measures[i];
                if m.person_only {
                    en.person = true;
                }
                Type::num(m.unit.dim.clone())
            }
            DeclRef::Kpi(i) => {
                let name = self.pkg.pkg(&r.alias).kpis[i].name.clone();
                if en.kind != EnvKind::Formula || en.row {
                    self.err("CTX01", at.start(), &subj, &format!("kpi '{}' chỉ được tham chiếu trong formula", name));
                    return Type::bad();
                }
                if local {
                    self.pkg.kpis[i].used = true;
                }
                if self.pkg.pkg(&r.alias).kpis[i].state == 1 {
                    self.err("REF03", at.start(), &subj, &format!("tham chiếu vòng tròn qua kpi '{}'", name));
                    return Type::bad();
                }
                if local {
                    self.infer_kpi(KpiId::Top(i));
                }
                let k = &self.pkg.pkg(&r.alias).kpis[i];
                if k.formula.is_none() {
                    let msg = format!("kpi '{}' không có formula nên không dùng làm giá trị được", name);
                    self.err("TYP01", at.start(), &subj, &msg);
                    return Type::bad();
                }
                if !k.dim_ok {
                    return Type::bad();
                }
                if k.person_only {
                    en.person = true;
                }
                Type::num(k.dim.clone())
            }
            d => {
                let msg = format!("'{}' là {}, không dùng trong biểu thức", expr_string(at), d.kind_name());
                self.err("TYP01", at.start(), &subj, &msg);
                Type::bad()
            }
        }
    }

    fn call_type(&mut self, x: &CallExpr, en: &mut Env) -> Type {
        let subj = en.subj.clone();
        if let Expr::Selector(sel) = &x.fun {
            if self.resolve(&x.fun).is_none() {
                let t = self.type_of(&sel.x, en);
                if t.k == TK::Bad {
                    return Type::bad();
                }
                if t.k != TK::Tasks {
                    self.err("TYP01", sel.sel.pos.clone(), &subj, &format!("không gọi được '.{}(…)' trên {}", sel.sel.name, t));
                    return Type::bad();
                }
                return self.method_type(&sel.sel, x, en);
            }
        }
        let Expr::Ident(id) = &x.fun else {
            self.err("TYP02", x.fun.start(), &subj, &format!("'{}' không phải hàm", expr_string(&x.fun)));
            return Type::bad();
        };
        let name = id.name.as_str();
        let arity = |c: &mut Self, min: usize, max: Option<usize>| -> bool {
            let n = x.args.len();
            if n < min || max.map(|m| n > m).unwrap_or(false) {
                let msg = format!("{} nhận {} đối số, đang có {}", builtin_func(name).unwrap_or(""), arity_text(min, max), n);
                c.err("TYP02", x.lparen.clone(), &subj, &msg);
                return false;
            }
            true
        };
        let args = |c: &mut Self, en: &mut Env| -> Option<Vec<Type>> {
            let mut ts = Vec::new();
            for a in &x.args {
                let t = c.type_of(a, en);
                if t.k == TK::Bad {
                    return None;
                }
                ts.push(t);
            }
            Some(ts)
        };
        let same_nums = |c: &mut Self, ts: &[Type]| -> Option<Type> {
            for (i, t) in ts.iter().enumerate() {
                if t.k != TK::Num {
                    let msg = format!("{} cần số, nhưng đối số thứ {} là {}", name, i + 1, t);
                    c.err("TYP01", x.args[i].start(), &subj, &msg);
                    return None;
                }
                if t.dim != ts[0].dim {
                    let msg = format!("{}: các đối số phải cùng đơn vị ({} và {})", name, ts[0].dim, t.dim);
                    c.err("UNI01", x.args[i].start(), &subj, &msg);
                    return None;
                }
            }
            Some(ts[0].clone())
        };
        match name {
            "plan" | "prev" => {
                if en.kind != EnvKind::Formula || en.row {
                    self.err("CTX01", id.pos.clone(), &subj, &format!("{}() chỉ dùng trong formula", name));
                    return Type::bad();
                }
                if !arity(self, 1, Some(1)) {
                    return Type::bad();
                }
                let (alias, mi) = match self.resolve(&x.args[0]) {
                    Some(Res { alias, decl: DeclRef::Measure(i) }) => (alias, i),
                    _ => {
                        let msg = format!("{}() chỉ nhận tên một measure, vd {}(doanhThu)", name, name);
                        self.err("TYP02", x.args[0].start(), &subj, &msg);
                        return Type::bad();
                    }
                };
                let m = &self.pkg.pkg(&alias).measures[mi];
                if !m.input && m.feed.is_empty() {
                    let what = if name == "plan" { "kế hoạch" } else { "số kỳ trước" };
                    let msg = format!(
                        "measure '{}' tính từ dữ liệu việc nên không có {}; {}() chỉ dùng cho measure nhập tay (from = input) hoặc lấy từ feed",
                        m.name, what, name
                    );
                    self.errh("CTX01", x.args[0].start(), &subj, &msg, "");
                    return Type::bad();
                }
                let (person, dim) = (m.person_only, m.unit.dim.clone());
                if alias.is_none() {
                    self.pkg.measures[mi].used = true;
                }
                if person {
                    en.person = true;
                }
                Type::num(dim)
            }
            "if" => {
                if !arity(self, 3, Some(3)) {
                    return Type::bad();
                }
                let Some(ts) = args(self, en) else { return Type::bad() };
                if ts[0].k != TK::Bool {
                    let msg = format!("if cần điều kiện đúng/sai ở đối số thứ nhất, nhưng là {}", ts[0]);
                    self.err("TYP01", x.args[0].start(), &subj, &msg);
                    return Type::bad();
                }
                for i in 1..=2 {
                    if ts[i].k != TK::Num {
                        let msg = format!("if cần số ở đối số thứ {}, nhưng là {}", i + 1, ts[i]);
                        self.err("TYP01", x.args[i].start(), &subj, &msg);
                        return Type::bad();
                    }
                }
                if ts[2].dim != ts[1].dim {
                    let msg = format!("if: hai nhánh phải cùng đơn vị ({} và {})", ts[1].dim, ts[2].dim);
                    self.err("UNI01", x.args[2].start(), &subj, &msg);
                    return Type::bad();
                }
                ts[1].clone()
            }
            "feed" => {
                self.errh("CTX01", id.pos.clone(), &subj, "feed(…) chỉ dùng làm nguồn của measure", "vd: measure kinhPhi VND { from = feed(\"giai_ngan\") }");
                Type::bad()
            }
            "attr" => {
                if en.kind != EnvKind::Selector {
                    self.err("CTX01", id.pos.clone(), &subj, "attr(…) chỉ dùng trong điều kiện for của template");
                    return Type::bad();
                }
                if !arity(self, 1, Some(1)) {
                    return Type::bad();
                }
                match &x.args[0] {
                    Expr::Str(s) if !s.value.is_empty() => {
                        let key = s.value.clone();
                        crate::v4::note_first(&mut self.pkg.used_attrs, &key, &id.pos);
                        Type::of(TK::Str)
                    }
                    _ => {
                        self.errh("TYP02", x.args[0].start(), &subj, "attr nhận tên thuộc tính dạng chuỗi", "vd: attr(\"khoi\") == \"P1\"");
                        Type::bad()
                    }
                }
            }
            "abs" => {
                if !arity(self, 1, Some(1)) {
                    return Type::bad();
                }
                let Some(ts) = args(self, en) else { return Type::bad() };
                same_nums(self, &ts).unwrap_or_else(Type::bad)
            }
            "min" | "max" | "mean" | "clamp" | "coalesce" => {
                let (lo, hi) = match name {
                    "mean" => (1, None),
                    "clamp" => (3, Some(3)),
                    _ => (2, None),
                };
                if !arity(self, lo, hi) {
                    return Type::bad();
                }
                let Some(ts) = args(self, en) else { return Type::bad() };
                same_nums(self, &ts).unwrap_or_else(Type::bad)
            }
            "tag" => {
                if !en.row {
                    self.err("CTX01", id.pos.clone(), &subj, "tag(\"…\") là điều kiện trên một việc, chỉ dùng trong tasks.where(…)");
                    return Type::bad();
                }
                if !arity(self, 1, Some(1)) {
                    return Type::bad();
                }
                let Some(ts) = args(self, en) else { return Type::bad() };
                if ts[0].k != TK::Str {
                    self.err("TYP01", x.args[0].start(), &subj, "tag(…) nhận một chuỗi, vd tag(\"NQ57\")");
                    return Type::bad();
                }
                Type::of(TK::Bool)
            }
            _ => {
                if let Some(nm) = self.pkg.names.get(name) {
                    let msg = format!("'{}' là {}, không gọi như hàm được", name, nm.decl.kind_name());
                    self.err("TYP02", id.pos.clone(), &subj, &msg);
                    return Type::bad();
                }
                let fnames: Vec<String> = FUNC_NAMES.iter().map(|s| s.to_string()).collect();
                let msg = format!("không có hàm '{}'{} (có: {})", name, suggest(name, &fnames), FUNC_NAMES.join(", "));
                self.err("REF01", id.pos.clone(), &subj, &msg);
                Type::bad()
            }
        }
    }

    fn method_type(&mut self, m: &Ident, x: &CallExpr, en: &mut Env) -> Type {
        let mut row = en.clone();
        row.row = true;
        let t = self.method_type_inner(m, x, en, &mut row);
        if row.person {
            en.person = true;
        }
        t
    }

    fn method_type_inner(&mut self, m: &Ident, x: &CallExpr, en: &Env, row: &mut Env) -> Type {
        let subj = en.subj.clone();
        let need = |c: &mut Self, n: usize| -> bool {
            if x.args.len() != n {
                let msg = format!("tasks.{} nhận đúng {} đối số, đang có {}", task_method(&m.name).unwrap_or(""), n, x.args.len());
                c.err("TYP02", x.lparen.clone(), &subj, &msg);
                return false;
            }
            true
        };
        match m.name.as_str() {
            "where" => {
                if !need(self, 1) {
                    return Type::bad();
                }
                let t = self.type_of(&x.args[0], row);
                if t.k == TK::Bad {
                    return Type::bad();
                }
                if t.k != TK::Bool {
                    let msg = format!("where(…) cần điều kiện đúng/sai, nhưng gặp {}", t);
                    self.err("TYP01", x.args[0].start(), &subj, &msg);
                    return Type::bad();
                }
                Type::of(TK::Tasks)
            }
            "count" => {
                if !need(self, 0) {
                    return Type::bad();
                }
                self.pkg.term_dims.insert(x.lparen.clone(), Dim::one("task"));
                Type::num(Dim::one("task"))
            }
            "sum" | "mean" | "min" | "max" => {
                if !need(self, 1) {
                    return Type::bad();
                }
                let t = self.type_of(&x.args[0], row);
                if t.k == TK::Bad {
                    return Type::bad();
                }
                if t.k != TK::Num {
                    let msg = format!("{}(…) cần biểu thức số trên mỗi việc, nhưng gặp {}", m.name, t);
                    self.err("TYP01", x.args[0].start(), &subj, &msg);
                    return Type::bad();
                }
                self.pkg.term_dims.insert(x.lparen.clone(), t.dim.clone());
                t
            }
            _ => {
                let names: Vec<String> = METHOD_NAMES.iter().map(|s| s.to_string()).collect();
                let msg = format!(
                    "tập việc không có phương thức '{}'{} (có: where, count, sum, mean, min, max)",
                    m.name,
                    suggest(&m.name, &names)
                );
                self.err("REF01", m.pos.clone(), &subj, &msg);
                Type::bad()
            }
        }
    }

    fn binary_type(&mut self, x: &BinaryExpr, en: &mut Env) -> Type {
        let l = self.type_of(&x.x, en);
        let r = self.type_of(&x.y, en);
        if l.k == TK::Bad || r.k == TK::Bad {
            return Type::bad();
        }
        let subj = en.subj.clone();
        let op = x.op.as_str();
        match x.op {
            Kind::Add | Kind::Sub => {
                if l.k != TK::Num || r.k != TK::Num {
                    self.err("TYP01", x.op_pos.clone(), &subj, &format!("phép '{}' cần hai số (đang là {} và {})", op, l, r));
                    return Type::bad();
                }
                if l.dim != r.dim {
                    let verb = if x.op == Kind::Add { "cộng" } else { "trừ" };
                    let msg = format!(
                        "không thể {} '{}' ({}) với '{}' ({})",
                        verb,
                        expr_string(&x.x),
                        dim_name(&l.dim),
                        expr_string(&x.y),
                        dim_name(&r.dim)
                    );
                    self.errh("UNI01", x.op_pos.clone(), &subj, &msg, &unit_hint(x, &l, &r));
                    return Type::bad();
                }
                l
            }
            Kind::Mul | Kind::Quo => {
                if l.k != TK::Num || r.k != TK::Num {
                    self.err("TYP01", x.op_pos.clone(), &subj, &format!("phép '{}' cần hai số (đang là {} và {})", op, l, r));
                    return Type::bad();
                }
                let sign = if x.op == Kind::Quo { -1 } else { 1 };
                Type::num(l.dim.mul(&r.dim, sign))
            }
            Kind::Lss | Kind::Leq | Kind::Gtr | Kind::Geq => {
                if l.k != TK::Num || r.k != TK::Num {
                    let msg = format!("phép so sánh '{}' cần hai số (đang là {} và {})", op, l, r);
                    self.err("TYP01", x.op_pos.clone(), &subj, &msg);
                    return Type::bad();
                }
                if l.dim != r.dim {
                    self.errh("UNI01", x.op_pos.clone(), &subj, &cmp_msg(x, &l, &r), &unit_hint(x, &l, &r));
                    return Type::bad();
                }
                Type::of(TK::Bool)
            }
            Kind::Eql | Kind::Neq => {
                if l.k != r.k || l.k == TK::Tasks || l.k == TK::List {
                    self.err("TYP01", x.op_pos.clone(), &subj, &format!("không so sánh '{}' giữa {} và {}", op, l, r));
                    return Type::bad();
                }
                if l.k == TK::Num && l.dim != r.dim {
                    self.errh("UNI01", x.op_pos.clone(), &subj, &cmp_msg(x, &l, &r), &unit_hint(x, &l, &r));
                    return Type::bad();
                }
                Type::of(TK::Bool)
            }
            Kind::In => {
                if r.k != TK::List {
                    let msg = format!("vế phải của 'in' phải là danh sách [ … ], đang là {}", r);
                    self.err("TYP01", x.op_pos.clone(), &subj, &msg);
                    return Type::bad();
                }
                if let Some(el) = &r.elem {
                    if el.k != l.k || (l.k == TK::Num && l.dim != el.dim) {
                        let msg = format!("'in': {} không cùng kiểu với phần tử danh sách ({})", l, el);
                        self.err("TYP01", x.op_pos.clone(), &subj, &msg);
                        return Type::bad();
                    }
                }
                Type::of(TK::Bool)
            }
            Kind::Land | Kind::Lor => {
                if l.k != TK::Bool || r.k != TK::Bool {
                    let msg = format!("phép '{}' cần hai giá trị đúng/sai (đang là {} và {})", op, l, r);
                    self.err("TYP01", x.op_pos.clone(), &subj, &msg);
                    return Type::bad();
                }
                Type::of(TK::Bool)
            }
            _ => Type::bad(),
        }
    }

    // ───────────────────────── giá trị hằng ─────────────────────────

    /// Tính một biểu thức hằng (số, %, số kèm đơn vị, param, + - * /).
    pub(crate) fn const_eval(&mut self, e: &Expr, ce: Option<&EnvConst>) -> Option<(f64, Dim)> {
        let subj = ce.map(|c| c.subj.clone()).unwrap_or_default();
        match e {
            Expr::Number(x) => {
                if x.percent {
                    return Some((x.value / 100.0, Dim::default()));
                }
                if let Some(ue) = &x.unit {
                    return match self.pkg.units.from_expr(ue) {
                        Ok(u) => Some((x.value * u.scale, u.dim)),
                        Err(msg) => {
                            self.err("SYN03", ue.pos.clone(), &subj, &msg);
                            None
                        }
                    };
                }
                if let Some(w) = ce.and_then(|c| c.expect.as_ref()) {
                    if w.dim.dimensionless() && (w.scale - 1.0).abs() > 1e-12 {
                        let msg = format!("số trơn {} mơ hồ với đơn vị {} ({} hay {}%?)", x.raw, w, x.raw, x.raw);
                        self.errh("UNI04", x.pos.clone(), &subj, &msg, "Ghi rõ phần trăm (vd 80%), hoặc khai báo unit = x nếu là bội số.");
                        return None;
                    }
                    return Some((x.value * w.scale, w.dim.clone()));
                }
                return Some((x.value, Dim::default()));
            }
            Expr::Paren(x) => return self.const_eval(&x.x, ce),
            Expr::Unary(x) if x.op == Kind::Sub => {
                return self.const_eval(&x.x, ce).map(|(v, d)| (-v, d));
            }
            Expr::Unary(_) => {}
            Expr::Ident(_) | Expr::Selector(_) => {
                if let Some(Res { alias, decl: DeclRef::Param(i) }) = self.resolve(e) {
                    if alias.is_none() {
                        self.pkg.params[i].used = true;
                    }
                    let p = &self.pkg.pkg(&alias).params[i];
                    if p.is_bool {
                        let msg = format!("param '{}' là tham số có/không (true | false), không dùng làm số", p.name);
                        self.err("TYP01", e.start(), &subj, &msg);
                        return None;
                    }
                    if !p.has_value {
                        let msg = format!(
                            "param '{}' chưa có giá trị (giá trị mặc định của param không được dùng param khác)",
                            p.name
                        );
                        self.err("TYP03", e.start(), &subj, &msg);
                        return None;
                    }
                    return Some((p.value, p.unit.dim.clone()));
                }
            }
            Expr::Binary(x) if matches!(x.op, Kind::Add | Kind::Sub | Kind::Mul | Kind::Quo) => {
                let inner_owned;
                let inner: Option<&EnvConst> = match ce {
                    Some(c) if x.op == Kind::Add || x.op == Kind::Sub => Some(c),
                    Some(_) => {
                        inner_owned = EnvConst { expect: None, subj: subj.clone() };
                        Some(&inner_owned)
                    }
                    None => None,
                };
                let a = self.const_eval(&x.x, inner);
                let b = self.const_eval(&x.y, inner);
                let (Some((a, da)), Some((b, db))) = (a, b) else { return None };
                return match x.op {
                    Kind::Add | Kind::Sub => {
                        if da != db {
                            let verb = if x.op == Kind::Add { "cộng" } else { "trừ" };
                            self.err("UNI01", x.op_pos.clone(), &subj, &format!("không thể {} {} với {}", verb, da, db));
                            return None;
                        }
                        Some((if x.op == Kind::Add { a + b } else { a - b }, da))
                    }
                    Kind::Mul => Some((a * b, da.mul(&db, 1))),
                    _ => {
                        if b == 0.0 {
                            self.err("TYP03", x.op_pos.clone(), &subj, "chia cho 0");
                            return None;
                        }
                        Some((a / b, da.mul(&db, -1)))
                    }
                };
            }
            _ => {}
        }
        if let Expr::Ident(id) = e {
            if self.pkg.units.atom(&id.name).is_some() {
                self.errh(
                    "SYN03",
                    id.pos.clone(),
                    &subj,
                    &format!("'{}' là tên đơn vị, không đứng một mình trong biểu thức", id.name),
                    "Đại lượng có đơn vị ghép viết trong ngoặc ngay sau số, vd 80000 (VND/employee), 5 (km/hour).",
                );
                return None;
            }
        }
        let msg = format!("'{}' không phải giá trị hằng", expr_string(e));
        self.errh("TYP03", e.start(), &subj, &msg, "Ở đây chỉ dùng số, %, số kèm đơn vị, param và + - * /.");
        None
    }
}

fn arity_text(min: usize, max: Option<usize>) -> String {
    match max {
        Some(m) if m == min => format!("đúng {}", min),
        None => format!("ít nhất {}", min),
        Some(m) => format!("{}–{}", min, m),
    }
}

fn context_hint(en: &Env) -> &'static str {
    match en.kind {
        EnvKind::Selector => return "Trong 'for' chỉ dùng: id, name, title, unit, scope, kind, attr(\"…\") và param.",
        EnvKind::Score => return "Trong score của kpi dùng: value, target, param.",
        EnvKind::Part => return "Trong score của part dùng: tên các KPI trong part và param.",
        EnvKind::Formula => {}
    }
    if en.row {
        return "Trong where/sum/mean dùng trường của việc: done, open, cancelled, onTime, late, overdue, key, tagged, proof, isOwner, isParticipant, isManaged, type, group, unit, status, errors, delays, weight, daysLate, tag(\"…\")";
    }
    ""
}

// ───────────────────────── gợi ý tên gần đúng ─────────────────────────

/// Gợi ý tên gần đúng: " — có phải ý là 'x'?" hoặc chuỗi rỗng. Ứng viên duyệt theo thứ tự được
/// truyền vào; khi hòa khoảng cách thì chọn ứng viên đứng trước.
pub(crate) fn suggest(name: &str, cands: &[String]) -> String {
    let mut best: Option<&str> = None;
    let mut bd = usize::MAX;
    let ln = to_lower(name);
    for c in cands {
        if c == name || c == "_" {
            continue;
        }
        let d = levenshtein(&ln, &to_lower(c));
        if d < bd {
            best = Some(c);
            bd = d;
        }
    }
    let limit = if name.chars().count() > 6 { 3 } else { 2 };
    match best {
        Some(b) if !b.is_empty() && bd <= limit => format!(" — có phải ý là '{}'?", b),
        _ => String::new(),
    }
}

fn levenshtein(a: &str, b: &str) -> usize {
    let ra: Vec<char> = a.chars().collect();
    let rb: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=rb.len()).collect();
    for i in 1..=ra.len() {
        let mut cur = vec![0; rb.len() + 1];
        cur[0] = i;
        for j in 1..=rb.len() {
            let cost = if ra[i - 1] == rb[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        prev = cur;
    }
    prev[rb.len()]
}

fn dim_name(d: &Dim) -> String {
    if d.dimensionless() {
        "không đơn vị".into()
    } else {
        d.to_string()
    }
}

fn cmp_msg(x: &BinaryExpr, l: &Type, r: &Type) -> String {
    format!(
        "không so sánh được '{}' ({}) với '{}' ({})",
        expr_string(&x.x),
        dim_name(&l.dim),
        expr_string(&x.y),
        dim_name(&r.dim)
    )
}

/// Gợi ý cách sửa khi hai vế khác đơn vị; hay gặp nhất là quên ghi đơn vị cho số trơn.
fn unit_hint(x: &BinaryExpr, l: &Type, r: &Type) -> String {
    fn bare(mut e: &Expr) -> Option<&crate::syntax::NumberLit> {
        while let Expr::Paren(p) = e {
            e = &p.x;
        }
        match e {
            Expr::Number(n) if n.unit.is_none() && !n.percent => Some(n),
            _ => None,
        }
    }
    if let Some(n) = bare(&x.y) {
        if !l.dim.dimensionless() {
            return format!("Số trơn không tự mang đơn vị; ghi rõ, vd {} {}.", n.raw, example_unit(&l.dim));
        }
    }
    if let Some(n) = bare(&x.x) {
        if !r.dim.dimensionless() {
            return format!("Số trơn không tự mang đơn vị; ghi rõ, vd {} {}.", n.raw, example_unit(&r.dim));
        }
    }
    "Hai vế phải cùng đơn vị (có thể khác bội số: hour với day được, hour với VND thì không).".into()
}

/// Một tên đơn vị tiêu biểu cho một thứ nguyên (để gợi ý).
fn example_unit(d: &Dim) -> String {
    for name in ["day", "hour", "VND", "km", "m2", "kg", "kWh", "task"] {
        if let Some(u) = builtin(name) {
            if &u.dim == d {
                return name.into();
            }
        }
    }
    let mut names: Vec<&str> = builtin_names().filter(|n| builtin(n).map(|u| &u.dim == d).unwrap_or(false)).collect();
    names.sort();
    if let Some(n) = names.first() {
        return n.to_string();
    }
    d.to_string()
}
