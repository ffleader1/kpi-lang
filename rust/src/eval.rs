//! Tính giá trị biểu thức trên số liệu — tương ứng `eval.go`.

use crate::check::EPS;
use crate::gofmt::{go_max, go_min};
use crate::data::{Data, MValue, PeriodValue, Person, Task};
use crate::diag::{Diagnostics, Ref};
use crate::program::{DeclRef, Kpi, Measure, Package, Review};
use crate::syntax::{expr_string, CallExpr, Expr, Ident, Kind, Pos};
use crate::units::pct_unit;
use std::collections::{HashMap, HashSet};

/// Giá trị lúc chạy.
#[derive(Clone, Debug)]
pub(crate) enum V<'a> {
    Num(f64),
    /// thiếu (chỉ có trong score của part: KPI chưa có điểm)
    Missing,
    Bool(bool),
    Str(String),
    Tasks(Vec<&'a Task>),
    List(Vec<V<'a>>),
}

impl<'a> V<'a> {
    pub fn n(&self) -> f64 {
        match self {
            V::Num(x) => *x,
            _ => 0.0,
        }
    }
    pub fn b(&self) -> bool {
        matches!(self, V::Bool(true))
    }
    fn s(&self) -> &str {
        match self {
            V::Str(s) => s,
            _ => "",
        }
    }
    pub fn missing(&self) -> bool {
        matches!(self, V::Missing)
    }
}

/// Không tính được (thiếu số liệu, chia cho 0, tập việc rỗng…).
#[derive(Clone, Debug)]
pub(crate) struct Undef {
    /// DAT02 thiếu số liệu | DAT03 không tính được | DAT04 thiếu minh chứng | DAT01 số liệu sai
    pub code: &'static str,
    pub msg: String,
    pub pos: Pos,
    /// Thứ thiếu / sai (SPEC §13.1); None nếu không chỉ được.
    pub r#ref: Option<Ref>,
}

pub(crate) fn undef(code: &'static str, msg: String, pos: Pos) -> Undef {
    Undef { code, msg, pos, r#ref: None }
}

impl Undef {
    pub(crate) fn with(mut self, r: Ref) -> Undef {
        self.r#ref = Some(r);
        self
    }

    /// Bản sao có ghi KPI đang chấm vào ref (không sửa bản đã nhớ trong memo).
    pub(crate) fn for_kpi(&self, name: &str, title: &str) -> Undef {
        let mut c = self.clone();
        if let Some(r) = &mut c.r#ref {
            if r.kpi.is_empty() {
                r.kpi = name.to_string();
                r.kpi_title = title.to_string();
            }
        }
        c
    }
}

pub(crate) fn measure_ref(m: &Measure, field: &str) -> Ref {
    Ref { kind: "measure".into(), name: m.name.clone(), title: m.title.clone(), field: field.to_string(), ..Ref::default() }
}

fn kind_ref(kind: &str) -> Ref {
    Ref { kind: kind.into(), ..Ref::default() }
}

type R<'a> = Result<V<'a>, Undef>;

/// Đối tượng đang được đánh giá (tổ chức hoặc một người).
pub(crate) struct Subject<'a> {
    /// "org" hoặc id người
    pub id: String,
    pub person: Option<&'a Person>,
    pub tasks: Vec<&'a Task>,
}

#[derive(Clone)]
pub(crate) struct Ctx<'a, 's> {
    /// gói của biểu thức đang tính (gói chính hoặc gói chuẩn)
    pub pkg: &'a Package,
    pub sub: &'s Subject<'a>,
    pub row: Option<&'a Task>,
    pub kpi: Option<&'a Kpi>,
    pub value: f64,
    pub target: Option<f64>,
    /// điểm các KPI trong part
    pub part: Option<&'s HashMap<String, Option<f64>>>,
    /// đang tính điều kiện for của template
    pub sel: bool,
}

impl<'a, 's> Ctx<'a, 's> {
    pub fn new(pkg: &'a Package, sub: &'s Subject<'a>) -> Self {
        Ctx { pkg, sub, row: None, kpi: None, value: 0.0, target: None, part: None, sel: false }
    }
}

#[derive(Clone)]
struct Memo {
    v: f64,
    err: Option<Undef>,
}

pub(crate) struct Evaluator<'a> {
    pub pkg: &'a Package,
    pub data: &'a Data,
    pub d: Diagnostics,
    memo_m: HashMap<(String, usize), Memo>,
    memo_k: HashMap<(String, usize), Memo>,
    pub people: HashMap<&'a str, &'a Person>,
    evid_ok: HashSet<String>,
    /// Some: ghi lại các tập việc đã tính (explain)
    pub trace: Option<Vec<crate::explain::TaskSet>>,
}

impl<'a> Evaluator<'a> {
    pub fn new(pkg: &'a Package, data: &'a Data, d: Diagnostics) -> Self {
        let mut people = HashMap::new();
        for p in &data.people {
            people.insert(p.id.as_str(), p);
        }
        Evaluator { pkg, data, d, memo_m: HashMap::new(), memo_k: HashMap::new(), people, evid_ok: HashSet::new(), trace: None }
    }

    /// Ghi một tập việc vào vết (mỗi biểu thức một lần).
    fn record(&mut self, expr: String, ts: &[&'a Task]) {
        let Some(tr) = self.trace.as_mut() else { return };
        if tr.iter().any(|s| s.expr == expr) {
            return;
        }
        tr.push(crate::explain::TaskSet { expr, tasks: ts.iter().map(|t| t.code.clone()).collect() });
    }

    pub(crate) fn lookup_decl(&self, x: &Expr, c: &Ctx<'a, '_>) -> Option<(&'a Package, DeclRef)> {
        self.lookup(x, c)
    }

    fn lookup(&self, x: &Expr, c: &Ctx<'a, '_>) -> Option<(&'a Package, DeclRef)> {
        let pkg = c.pkg;
        match x {
            Expr::Ident(v) => pkg.names.get(&v.name).map(|n| (pkg, n.decl)),
            Expr::Selector(v) => {
                if let Expr::Ident(id) = &v.x {
                    if let Some(p) = pkg.imports.get(&id.name) {
                        return p.names.get(&v.sel.name).map(|n| (p, n.decl));
                    }
                }
                None
            }
            _ => None,
        }
    }

    /// Mẫu số bằng 0 là gì — tập việc, một measure (số thực tế hay kế hoạch), hay biểu thức khác.
    fn divisor_ref(&self, y: &Expr, c: &Ctx<'a, '_>) -> Ref {
        let mut y = y;
        while let Expr::Paren(p) = y {
            y = &p.x;
        }
        if let Expr::Call(call) = y {
            if let Expr::Ident(id) = &call.fun {
                if (id.name == "plan" || id.name == "prev") && call.args.len() == 1 {
                    if let Some((p, DeclRef::Measure(i))) = self.lookup(&call.args[0], c) {
                        return measure_ref(&p.measures[i], &id.name);
                    }
                }
            }
            if let Expr::Selector(sel) = &call.fun {
                if matches!(sel.sel.name.as_str(), "count" | "sum" | "mean" | "min" | "max") {
                    return kind_ref("tasks");
                }
            }
        }
        if let Some((p, DeclRef::Measure(i))) = self.lookup(y, c) {
            return measure_ref(&p.measures[i], "actual");
        }
        Ref { kind: "expr".into(), name: expr_string(y), ..Ref::default() }
    }

    /// Tính một biểu thức đã qua kiểm tra kiểu.
    pub fn eval(&mut self, x: &'a Expr, c: &Ctx<'a, '_>) -> R<'a> {
        match x {
            Expr::Number(n) => {
                if n.percent {
                    return Ok(V::Num(n.value / 100.0));
                }
                if let Some(ue) = &n.unit {
                    let scale = c.pkg.units.from_expr(ue).map(|u| u.scale).unwrap_or(0.0);
                    return Ok(V::Num(n.value * scale));
                }
                Ok(V::Num(n.value))
            }
            Expr::Str(s) => Ok(V::Str(s.value.clone())),
            Expr::Bool(b) => Ok(V::Bool(b.value)),
            Expr::Paren(p) => self.eval(&p.x, c),
            Expr::List(l) => {
                let mut out = Vec::new();
                for el in &l.elems {
                    out.push(self.eval(el, c)?);
                }
                Ok(V::List(out))
            }
            Expr::Ident(n) => self.ident(n, x, c),
            Expr::Selector(_) => {
                let d = self.lookup(x, c);
                self.decl(d, x, c)
            }
            Expr::Unary(u) => {
                let v = self.eval(&u.x, c)?;
                if v.missing() {
                    return Ok(v);
                }
                if u.op == Kind::Sub {
                    return Ok(V::Num(-v.n()));
                }
                Ok(V::Bool(!v.b()))
            }
            Expr::Binary(_) => self.binary(x, c),
            Expr::Call(call) => self.call(call, c),
            _ => Err(undef("DAT03", "biểu thức không tính được".into(), x.start())),
        }
    }

    fn ident(&mut self, n: &'a Ident, x: &'a Expr, c: &Ctx<'a, '_>) -> R<'a> {
        if let Some(row) = c.row {
            if let Some(v) = self.task_field(row, &n.name, c.sub) {
                return Ok(v);
            }
        }
        match n.name.as_str() {
            "tasks" if c.row.is_none() => return Ok(V::Tasks(c.sub.tasks.clone())),
            "value" if c.kpi.is_some() => return Ok(V::Num(c.value)),
            "target" if c.kpi.is_some() && c.target.is_some() => return Ok(V::Num(c.target.unwrap())),
            _ => {}
        }
        if let Some(part) = c.part {
            if let Some(s) = part.get(&n.name) {
                return Ok(match s {
                    None => V::Missing,
                    Some(v) => V::Num(*v),
                });
            }
        }
        if c.sel {
            if let Some(p) = c.sub.person {
                let v = match n.name.as_str() {
                    "id" => Some(&p.id),
                    "name" => Some(&p.name),
                    "title" => Some(&p.title),
                    "unit" => Some(&p.unit),
                    "scope" => Some(&p.scope),
                    "kind" => Some(&p.kind),
                    _ => None,
                };
                if let Some(v) = v {
                    return Ok(V::Str(v.clone()));
                }
            }
        }
        let d = self.lookup(x, c);
        self.decl(d, x, c)
    }

    fn decl(&mut self, d: Option<(&'a Package, DeclRef)>, at: &Expr, c: &Ctx<'a, '_>) -> R<'a> {
        match d {
            Some((p, DeclRef::Param(i))) if p.params[i].is_bool => Ok(V::Bool(p.params[i].bool_value)),
            Some((p, DeclRef::Param(i))) => Ok(V::Num(p.params[i].value)),
            Some((p, DeclRef::Measure(i))) => self.measure(p, &p.measures[i], c.sub, "actual").map(V::Num),
            Some((p, DeclRef::Kpi(i))) => self.kpi_value(p, &p.kpis[i], c.sub).map(V::Num),
            _ => Err(undef("DAT03", format!("'{}' không tính được", expr_string(at)), at.start())),
        }
    }

    pub fn task_field(&self, t: &'a Task, name: &str, s: &Subject<'a>) -> Option<V<'a>> {
        let as_of = self.data.as_of.unwrap();
        let done = t.status == "done";
        Some(match name {
            "done" => V::Bool(done),
            "open" => V::Bool(!done && t.status != "cancelled"),
            "cancelled" => V::Bool(t.status == "cancelled"),
            "paused" => V::Bool(t.status == "paused"),
            "onTime" => V::Bool(done && matches!((t.due, t.done), (Some(du), Some(dn)) if dn <= du)),
            "late" => V::Bool(done && matches!((t.due, t.done), (Some(du), Some(dn)) if dn > du)),
            "overdue" => V::Bool(!done && t.status != "cancelled" && matches!(t.due, Some(du) if du < as_of)),
            "key" => V::Bool(t.key),
            "tagged" => V::Bool(!t.tags.is_empty()),
            "proof" => V::Bool(t.proof),
            "type" => V::Str(t.r#type.clone()),
            "group" => V::Str(t.group.clone()),
            "unit" => V::Str(t.unit.clone()),
            "status" => V::Str(t.status.clone()),
            "code" => V::Str(t.code.clone()),
            "errors" => V::Num(t.errors),
            "delays" => V::Num(t.delays),
            "weight" => V::Num(t.weight.unwrap_or(1.0)),
            "daysLate" => {
                let mut days = 0.0;
                if let Some(due) = t.due {
                    let end = match (done, t.done) {
                        (true, Some(dn)) => dn,
                        _ => as_of,
                    };
                    days = go_max(0.0, end.days_since(&due) as f64);
                }
                V::Num(days * 86400.0)
            }
            "isOwner" | "isParticipant" | "isManaged" => {
                let Some(p) = s.person else { return Some(V::Bool(false)) };
                match name {
                    "isOwner" => V::Bool(t.owner == p.id),
                    "isParticipant" => V::Bool(t.owner == p.id || t.people.contains(&p.id) || t.pct == p.id),
                    _ => V::Bool(match p.scope.as_str() {
                        "all" => true,
                        "unit" => !p.unit.is_empty() && t.unit == p.unit,
                        "pct" => t.pct == p.id,
                        _ => false,
                    }),
                }
            }
            _ => return None,
        })
    }

    fn binary(&mut self, x: &'a Expr, c: &Ctx<'a, '_>) -> R<'a> {
        let Expr::Binary(n) = x else { unreachable!() };
        // && || ngắn mạch
        if n.op == Kind::Land || n.op == Kind::Lor {
            let l = self.eval(&n.x, c)?;
            if n.op == Kind::Land && !l.b() {
                return Ok(V::Bool(false));
            }
            if n.op == Kind::Lor && l.b() {
                return Ok(V::Bool(true));
            }
            return self.eval(&n.y, c);
        }
        let l = self.eval(&n.x, c)?;
        let r = self.eval(&n.y, c)?;
        if l.missing() || r.missing() {
            return Ok(V::Missing);
        }
        Ok(match n.op {
            Kind::Add => V::Num(l.n() + r.n()),
            Kind::Sub => V::Num(l.n() - r.n()),
            Kind::Mul => V::Num(l.n() * r.n()),
            Kind::Quo => {
                if r.n() == 0.0 {
                    return Err(undef("DAT03", format!("chia cho 0 ('{}' bằng 0)", expr_string(&n.y)), n.op_pos.clone())
                        .with(self.divisor_ref(&n.y, c)));
                }
                V::Num(l.n() / r.n())
            }
            Kind::Lss => V::Bool(l.n() < r.n()),
            Kind::Leq => V::Bool(l.n() <= r.n()),
            Kind::Gtr => V::Bool(l.n() > r.n()),
            Kind::Geq => V::Bool(l.n() >= r.n()),
            Kind::Eql | Kind::Neq => {
                let eq = match (&l, &r) {
                    (V::Num(a), _) => (a - r.n()).abs() < 1e-12,
                    (V::Str(a), _) => a == r.s(),
                    (V::Bool(a), _) => *a == r.b(),
                    _ => false,
                };
                V::Bool(if n.op == Kind::Neq { !eq } else { eq })
            }
            Kind::In => {
                let items: &[V] = match &r {
                    V::List(v) => v,
                    _ => &[],
                };
                for it in items {
                    let hit = match &l {
                        V::Str(a) => it.s() == a,
                        V::Num(a) => (it.n() - a).abs() < 1e-12,
                        _ => false,
                    };
                    if hit {
                        return Ok(V::Bool(true));
                    }
                }
                V::Bool(false)
            }
            _ => return Err(undef("DAT03", "phép tính không hỗ trợ".into(), n.op_pos.clone())),
        })
    }

    fn call(&mut self, n: &'a CallExpr, c: &Ctx<'a, '_>) -> R<'a> {
        if let Expr::Selector(sel) = &n.fun {
            if self.lookup(&n.fun, c).is_none() {
                let set = self.eval(&sel.x, c)?;
                let ts = match set {
                    V::Tasks(t) => t,
                    _ => Vec::new(),
                };
                if self.trace.is_some() && sel.sel.name != "where" && matches!(&sel.x, Expr::Ident(id) if id.name == "tasks") {
                    self.record("tasks".to_string(), &ts);
                }
                let r = self.method(&sel.sel.name, ts, n, c);
                if self.trace.is_some() && sel.sel.name == "where" {
                    if let Ok(V::Tasks(out)) = &r {
                        let expr = format!("{}.where({})", expr_string(&sel.x), expr_string(&n.args[0]));
                        self.record(expr, out);
                    }
                }
                return r;
            }
        }
        let Expr::Ident(id) = &n.fun else {
            return Err(undef("DAT03", "biểu thức không tính được".into(), n.fun.start()));
        };
        match id.name.as_str() {
            "plan" | "prev" => {
                let Some((p, DeclRef::Measure(i))) = self.lookup(&n.args[0], c) else {
                    return Err(undef("DAT03", "biểu thức không tính được".into(), n.args[0].start()));
                };
                return self.measure(p, &p.measures[i], c.sub, &id.name).map(V::Num);
            }
            "tag" => {
                let v = self.eval(&n.args[0], c)?;
                let has = c.row.map(|r| r.tags.iter().any(|t| t == v.s())).unwrap_or(false);
                return Ok(V::Bool(has));
            }
            "attr" => {
                let v = self.eval(&n.args[0], c)?;
                let s = c.sub.person.and_then(|p| p.attrs.get(v.s())).cloned().unwrap_or_default();
                return Ok(V::Str(s));
            }
            "if" => {
                let cv = self.eval(&n.args[0], c)?;
                return if cv.b() { self.eval(&n.args[1], c) } else { self.eval(&n.args[2], c) };
            }
            "coalesce" => {
                for (i, a) in n.args.iter().enumerate() {
                    match self.eval(a, c) {
                        Err(e) => {
                            if (e.code == "DAT02" || e.code == "DAT03") && i < n.args.len() - 1 {
                                continue;
                            }
                            return Err(e);
                        }
                        Ok(v) => {
                            if !v.missing() {
                                return Ok(v);
                            }
                        }
                    }
                }
                return Ok(V::Missing);
            }
            _ => {}
        }
        let name = id.name.as_str();
        let mut xs = Vec::new();
        for a in &n.args {
            let v = self.eval(a, c)?;
            if v.missing() {
                if name == "mean" || name == "min" || name == "max" {
                    continue; // KPI chưa có điểm: không tính vào
                }
                return Ok(V::Missing);
            }
            xs.push(v.n());
        }
        if xs.is_empty() {
            return Ok(V::Missing);
        }
        Ok(V::Num(match name {
            "abs" => xs[0].abs(),
            "min" => slice_min(&xs),
            "max" => slice_max(&xs),
            "mean" => xs.iter().sum::<f64>() / xs.len() as f64,
            "clamp" => go_max(xs[1], go_min(xs[2], xs[0])),
            _ => return Err(undef("DAT03", format!("hàm không hỗ trợ: {}", name), id.pos.clone())),
        }))
    }

    fn method(&mut self, name: &str, ts: Vec<&'a Task>, n: &'a CallExpr, c: &Ctx<'a, '_>) -> R<'a> {
        match name {
            "where" => {
                let mut out = Vec::new();
                for t in ts {
                    let mut rc = c.clone();
                    rc.row = Some(t);
                    let v = self.eval(&n.args[0], &rc)?;
                    if v.b() {
                        out.push(t);
                    }
                }
                return Ok(V::Tasks(out));
            }
            "count" => return Ok(V::Num(ts.len() as f64)),
            _ => {}
        }
        if ts.is_empty() && name != "sum" {
            return Err(undef("DAT03", format!("tập việc rỗng nên không có {}", name), n.lparen.clone()).with(kind_ref("tasks")));
        }
        let mut xs = Vec::new();
        for t in ts {
            let mut rc = c.clone();
            rc.row = Some(t);
            let v = self.eval(&n.args[0], &rc)?;
            xs.push(v.n());
        }
        Ok(V::Num(match name {
            "sum" => xs.iter().sum(),
            "mean" => xs.iter().sum::<f64>() / xs.len() as f64,
            "min" => slice_min(&xs),
            "max" => slice_max(&xs),
            _ => return Err(undef("DAT03", format!("phương thức không hỗ trợ: {}", name), n.lparen.clone())),
        }))
    }

    /// Giá trị của một measure cho đối tượng (field: actual | plan | prev).
    pub fn measure(&mut self, owner: &'a Package, m: &'a Measure, s: &Subject<'a>, field: &str) -> Result<f64, Undef> {
        if let Some(from) = &m.from {
            if field != "actual" {
                return Err(undef("DAT03", format!("measure tính từ việc không có {}", field), m.pos.clone()));
            }
            let key = (s.id.clone(), m as *const Measure as usize);
            if let Some(mm) = self.memo_m.get(&key) {
                return mm.err.clone().map_or(Ok(mm.v), Err);
            }
            let r = self.eval(from, &Ctx::new(owner, s));
            let memo = match &r {
                Ok(v) => Memo { v: v.n(), err: None },
                Err(e) => Memo { v: 0.0, err: Some(e.clone()) },
            };
            self.memo_m.insert(key, memo.clone());
            return memo.err.map_or(Ok(memo.v), Err);
        }
        let (mv, where_, key) = if !m.feed.is_empty() {
            // v4: số do chương trình nhúng gửi trong feeds (§17.3)
            (self.data.feeds.get(&m.feed).and_then(|x| x.as_ref()), "feeds".to_string(), m.feed.clone())
        } else if m.scope == "person" {
            let Some(p) = s.person else {
                return Err(undef("DAT03", format!("measure '{}' là số của từng người, không có cho tổ chức", m.name), m.pos.clone()));
            };
            let mv = self.data.person_measures.get(&p.id).and_then(|x| x.get(&m.name)).and_then(|x| x.as_ref());
            (mv, format!("person_measures.{}", p.id), m.name.clone())
        } else {
            (self.data.measures.get(&m.name).and_then(|x| x.as_ref()), "measures".to_string(), m.name.clone())
        };
        let lbl = match field {
            "actual" => "thực tế",
            "plan" => "kế hoạch",
            _ => "kỳ trước",
        };
        let Some(mv) = mv else {
            return Err(undef("DAT02", format!("thiếu số liệu {} của measure '{}' ({}.{})", lbl, m.name, where_, key), m.pos.clone())
                .with(measure_ref(m, field)));
        };
        if !mv.periods.is_empty() && field != "prev" {
            return self.measure_periods(m, mv, field, &where_, &key, lbl);
        }
        if m.evidence == "required" && mv.evidence.is_empty() {
            let key = format!("{}.{}", where_, key);
            return Err(undef(
                "DAT04",
                format!("measure '{}' bắt buộc có minh chứng nhưng {} chưa có evidence", m.name, key),
                self.data.pos(mv.line),
            )
            .with(measure_ref(m, field)));
        }
        let q = match field {
            "actual" => &mv.actual,
            "plan" => &mv.plan,
            _ => &mv.prev,
        };
        let Some(q) = q else {
            return Err(undef(
                "DAT02",
                format!("thiếu số liệu {} của measure '{}' ({}.{}.{})", lbl, m.name, where_, key, field),
                self.data.pos(mv.line),
            )
            .with(measure_ref(m, field)));
        };
        self.pkg
            .units
            .quantity(&q.raw, &m.unit)
            .map_err(|msg| undef("DAT01", format!("measure '{}' ({}): {}", m.name, field, msg), self.data.pos(q.line)).with(measure_ref(m, field)))
    }

    /// Số của measure nhập tay ghi theo từng kỳ con (periods), gộp theo agg: last = kỳ cuối danh sách,
    /// sum = cộng, mean = trung bình, min/max. Kỳ thiếu số của field thì bỏ qua; measure
    /// evidence = required thì mọi kỳ được dùng phải có minh chứng.
    fn measure_periods(&mut self, m: &Measure, mv: &MValue, field: &str, where_: &str, key: &str, lbl: &str) -> Result<f64, Undef> {
        let mut used: Vec<&PeriodValue> =
            mv.periods.iter().filter(|pv| if field == "plan" { pv.plan.is_some() } else { pv.actual.is_some() }).collect();
        if m.agg == "last" && used.len() > 1 {
            used = vec![used[used.len() - 1]];
        }
        let mut xs = Vec::new();
        for pv in used {
            let q = if field == "plan" { pv.plan.as_ref().unwrap() } else { pv.actual.as_ref().unwrap() };
            if m.evidence == "required" && pv.evidence.is_empty() {
                return Err(undef(
                    "DAT04",
                    format!(
                        "measure '{}' bắt buộc có minh chứng nhưng kỳ {} ({}.{}.periods) chưa có evidence",
                        m.name, pv.period, where_, key
                    ),
                    self.data.pos(pv.line),
                )
                .with(Ref { period: pv.period.clone(), ..measure_ref(m, field) }));
            }
            let v = self.pkg.units.quantity(&q.raw, &m.unit).map_err(|msg| {
                undef("DAT01", format!("measure '{}' kỳ {} ({}): {}", m.name, pv.period, field, msg), self.data.pos(q.line))
                    .with(Ref { period: pv.period.clone(), ..measure_ref(m, field) })
            })?;
            xs.push(v);
        }
        if xs.is_empty() {
            return Err(undef(
                "DAT02",
                format!("thiếu số liệu {} của measure '{}' ({}.{}.periods)", lbl, m.name, where_, key),
                self.data.pos(mv.line),
            )
            .with(measure_ref(m, field)));
        }
        Ok(match m.agg.as_str() {
            "sum" | "mean" => {
                let mut t = 0.0;
                for x in &xs {
                    t += x;
                }
                if m.agg == "mean" {
                    t /= xs.len() as f64;
                }
                t
            }
            "min" => slice_min(&xs),
            "max" => slice_max(&xs),
            _ => xs[xs.len() - 1],
        })
    }

    pub fn kpi_value(&mut self, owner: &'a Package, k: &'a Kpi, s: &Subject<'a>) -> Result<f64, Undef> {
        let key = (s.id.clone(), k as *const Kpi as usize);
        if let Some(mm) = self.memo_k.get(&key) {
            return mm.err.clone().map_or(Ok(mm.v), Err);
        }
        let r = match &k.formula {
            Some(f) => self.eval(f, &Ctx::new(owner, s)),
            None => Err(undef("DAT03", "biểu thức không tính được".into(), k.pos.clone())),
        };
        let memo = match &r {
            Ok(v) => Memo { v: v.n(), err: None },
            Err(e) => Memo { v: 0.0, err: Some(e.clone()) },
        };
        self.memo_k.insert(key, memo.clone());
        memo.err.map_or(Ok(memo.v), Err)
    }

    /// Điểm chấm tay = Σ tỷ lệ × điểm của từng bên.
    pub fn review_score(&mut self, r: &Review, s: &Subject<'a>, item: &str, title: &str, pos: &Pos) -> Result<f64, Undef> {
        let rref = |f: &str| Ref { kind: "review".into(), name: item.to_string(), title: title.to_string(), field: f.to_string(), ..Ref::default() };
        let got = self.data.reviews.get(&s.id).and_then(|x| x.get(item));
        let mut total = 0.0;
        let mut missing = Vec::new();
        for role in &r.roles {
            let Some(q) = got.and_then(|g| g.get(role)) else {
                missing.push(role.clone());
                continue;
            };
            let v = self
                .pkg
                .units
                .quantity(&q.raw, &pct_unit())
                .map_err(|msg| undef("DAT01", format!("điểm {} của '{}': {}", role, item, msg), self.data.pos(q.line)).with(rref(role)))?;
            if v < 0.0 || v > 1.2 + EPS {
                return Err(undef("DAT01", format!("điểm {} của '{}' = {} nằm ngoài 0%–120%", role, item, q.raw), self.data.pos(q.line))
                    .with(rref(role)));
            }
            total += r.weights[role] * v;
        }
        if !missing.is_empty() {
            return Err(undef(
                "DAT02",
                format!("chưa có điểm đánh giá {} cho '{}' (reviews.{}.{})", missing.join(", "), item, s.id, item),
                pos.clone(),
            )
            .with(rref(&missing.join(", "))));
        }
        Ok(total)
    }

    /// Báo một lỗi số liệu (mỗi đối tượng + thông báo chỉ một lần).
    pub fn report(&mut self, err: &Option<Undef>, subj: &str) {
        let Some(err) = err else { return };
        let key = format!("{}|{}", subj, err.msg);
        if !self.evid_ok.insert(key) {
            return;
        }
        self.d.add_ref(err.code, err.pos.clone(), subj, &err.msg, "", err.r#ref.clone());
    }
}

/// `slices.Min` của Go: có NaN thì ra NaN; −0 nhỏ hơn +0.
fn slice_min(xs: &[f64]) -> f64 {
    if xs.iter().any(|x| x.is_nan()) {
        return f64::NAN;
    }
    xs[1..].iter().fold(xs[0], |m, &x| go_min(m, x))
}

/// `slices.Max` của Go.
fn slice_max(xs: &[f64]) -> f64 {
    if xs.iter().any(|x| x.is_nan()) {
        return f64::NAN;
    }
    xs[1..].iter().fold(xs[0], |m, &x| go_max(m, x))
}
