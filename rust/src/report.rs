//! Chấm điểm toàn bộ và báo cáo — tương ứng `report.go`.

use crate::check::pct;
use crate::data::Data;
use crate::diag::{Diagnostics, Ref};
use crate::eval::{undef, Ctx, Evaluator, Subject, Undef};
use crate::program::{DeclRef, Eval, GradingRef, Package, PartItem};
use crate::scoring::{level_of_score, score_value};
use crate::syntax::{Expr, Pos};
use crate::units::{builtin, fmt_num, Dim, Unit};
use serde::{Serialize, Serializer};
use std::collections::HashMap;

/// Go in slice rỗng (nil) thành `null`.
pub(crate) fn null_if_empty<T: Serialize, S: Serializer>(v: &[T], s: S) -> Result<S::Ok, S::Error> {
    if v.is_empty() {
        s.serialize_none()
    } else {
        v.serialize(s)
    }
}

fn is_zero(v: &usize) -> bool {
    *v == 0
}

fn is_false(v: &bool) -> bool {
    !*v
}

/// Kết quả một KPI trong part.
#[derive(Clone, Debug, Serialize)]
pub struct ItemResult {
    pub kpi: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    pub mode: String,
    /// theo đơn vị hiển thị
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub level: usize,
    /// 0..1.2
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    pub weight: f64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// (v3) note nói về cái gì (như Diagnostic.ref, SPEC §13.1)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note_ref: Option<Ref>,
    /// các số thành phần của công thức (tử số, mẫu số, measure, kế hoạch…), theo thứ tự trong công thức
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub terms: Vec<Term>,
    /// ngưỡng ngay dưới và ngay trên giá trị (chỉ KPI chấm theo levels)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub threshold: Option<Threshold>,
}

/// Một số thành phần của công thức, theo đơn vị hiển thị (task = số việc; thời gian = ngày).
#[derive(Clone, Debug, Serialize)]
pub struct Term {
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
}

/// Ngưỡng gần nhất dưới (≤) và trên (>) giá trị KPI, theo đơn vị hiển thị.
#[derive(Clone, Debug, Serialize)]
pub struct Threshold {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub below: Option<ThresholdMark>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub above: Option<ThresholdMark>,
}

/// Một ngưỡng và tên mức mà ngưỡng đó mở ra (theo chiều tích cực của KPI).
#[derive(Clone, Debug, Serialize)]
pub struct ThresholdMark {
    pub value: f64,
    pub level_name: String,
}

/// Một chỉ báo theo dõi (không tính điểm).
#[derive(Clone, Debug, Serialize)]
pub struct WatchResult {
    pub kpi: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// (v3) note nói về cái gì (như Diagnostic.ref, SPEC §13.1)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note_ref: Option<Ref>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PartResult {
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    pub weight: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    /// kpis | score | review
    pub mode: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<ItemResult>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// (v3) note nói về cái gì (như Diagnostic.ref, SPEC §13.1)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note_ref: Option<Ref>,
}

#[derive(Clone, Debug, Serialize)]
pub struct EvalResult {
    /// "org" hoặc id người
    pub subject: String,
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
    pub template: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    pub coverage: f64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub grade: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub capped_from: String,
    #[serde(serialize_with = "null_if_empty")]
    pub parts: Vec<PartResult>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub watch: Vec<WatchResult>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ParamValue {
    pub name: String,
    pub value: String,
    #[serde(skip_serializing_if = "is_false")]
    pub overridden: bool,
}

/// Kết quả chấm điểm một kỳ. JSON giống hệt `kpil score --json` của bản Go.
#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub package: String,
    pub period: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<ParamValue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub org: Option<EvalResult>,
    #[serde(serialize_with = "null_if_empty")]
    pub people: Vec<EvalResult>,
}

/// Chấm toàn bộ: org và từng người theo template khớp.
/// Tham số đã dùng (SPEC §9): của gói chính, rồi của các gói chuẩn đã import, tên kèm bí danh
/// gói ("nd335.mucTruMoiLoi"), theo thứ tự bí danh.
fn report_params(pkg: &Package) -> Vec<ParamValue> {
    let mut out: Vec<ParamValue> =
        pkg.params.iter().map(|p| ParamValue { name: p.name.clone(), value: p.raw.clone(), overridden: p.overridden }).collect();
    for (alias, ip) in &pkg.imports {
        for p in &ip.params {
            out.push(ParamValue { name: format!("{}.{}", alias, p.name), value: p.raw.clone(), overridden: p.overridden });
        }
    }
    out
}

pub fn score(pkg: &Package, data: &Data) -> (Report, Diagnostics) {
    let d = Diagnostics { list: Vec::new(), policy: Some(pkg.policy.clone()) };
    let mut e = Evaluator::new(pkg, data, d);
    let mut r = Report {
        package: pkg.name.clone(),
        period: format!("{} → {}", data.period.from.unwrap(), data.period.to.unwrap()),
        params: report_params(pkg),
        org: None,
        people: Vec::new(),
    };
    let tasks = data.tasks_in_period();
    e.check_data();
    if let Some(org) = &pkg.org {
        let s = Subject { id: "org".into(), person: None, tasks: tasks.clone() };
        r.org = Some(e.evaluate(org, &s));
    }
    let file_pos = Pos::file_only(&data.file);
    for p in &data.people {
        if pkg.templates.is_empty() {
            break; // bộ KPI không có KPI cá nhân
        }
        let mut matched: Vec<&Eval> = Vec::new();
        let sel_sub = Subject { id: p.id.clone(), person: Some(p), tasks: Vec::new() };
        for t in &pkg.templates {
            let Some(sel) = &t.selector else { continue };
            let mut c = Ctx::new(pkg, &sel_sub);
            c.sel = true;
            if let Ok(v) = e.eval(sel, &c) {
                if v.b() {
                    matched.push(t);
                }
            }
        }
        if matched.len() != 1 {
            if matched.is_empty() {
                let msg = format!("{} ({}) không khớp template nào nên không được chấm", p.name, p.title);
                e.d.add("TPL02", file_pos.clone(), &p.id, &msg, "");
            } else {
                let names: Vec<&str> = matched.iter().map(|m| m.name.as_str()).collect();
                let msg = format!("{} khớp nhiều template ({})", p.name, names.join(", "));
                e.d.add("TPL02", file_pos.clone(), &p.id, &msg, "");
            }
            continue;
        }
        let t = matched[0];
        let s = Subject { id: p.id.clone(), person: Some(p), tasks: tasks.clone() };
        let mut res = e.evaluate(t, &s);
        res.title = p.title.clone();
        res.unit = p.unit.clone();
        if let (Some(org_res), Some(org)) = (&r.org, &pkg.org) {
            if t.capped_by == "org" && !org_res.grade.is_empty() && !res.grade.is_empty() && t.grading.is_some() && t.grading == org.grading {
                let g = pkg.grading(t.grading.as_ref().unwrap());
                if g.rank(&res.grade) > g.rank(&org_res.grade) {
                    res.capped_from = res.grade.clone();
                    res.grade = org_res.grade.clone();
                    let msg = format!(
                        "{}: '{}' hạ xuống '{}' vì không được cao hơn xếp loại của tổ chức",
                        p.name, res.capped_from, res.grade
                    );
                    e.d.add("CAP01", t.pos.clone(), &p.id, &msg, "");
                }
            }
        }
        r.people.push(res);
    }
    e.quota(&r);
    (r, e.d)
}

struct Weighted {
    w: f64,
    s: Option<f64>,
}

impl<'a> Evaluator<'a> {
    pub(crate) fn check_data(&mut self) {
        let fp = Pos::file_only(&self.data.file);
        let data = self.data;
        // ref (§13.1): việc / người / measure mà chẩn đoán nói tới.
        let task = |t: &crate::data::Task, field: &str| Some(Ref { kind: "task".into(), name: t.code.clone(), title: t.name.clone(), field: field.into(), ..Default::default() });
        let person = |id: &str, name: &str, field: &str| Some(Ref { kind: "person".into(), name: id.into(), title: name.into(), field: field.into(), ..Default::default() });
        let measure = |name: &str, title: &str, field: &str| Some(Ref { kind: "measure".into(), name: name.into(), title: title.into(), field: field.into(), ..Default::default() });
        for name in data.measures.keys() {
            let m = match self.pkg.names.get(name).map(|n| n.decl) {
                Some(crate::program::DeclRef::Measure(i)) => Some(&self.pkg.measures[i]),
                _ => None,
            };
            match m {
                None => self.d.add_ref(
                    "DAT05",
                    fp.clone(),
                    "measures",
                    &format!("'{}' không phải measure nào trong bộ KPI", name),
                    "",
                    measure(name, "", "unknown"),
                ),
                Some(m) if !m.feed.is_empty() => self.d.add_ref(
                    "DAT05",
                    fp.clone(),
                    "measures",
                    &format!("measure '{}' lấy số từ feed({}), số nhập tay bị bỏ qua", name, crate::gofmt::quote(&m.feed)),
                    "",
                    measure(name, &m.title, "computed"),
                ),
                Some(m) if !m.input => self.d.add_ref(
                    "DAT05",
                    fp.clone(),
                    "measures",
                    &format!("measure '{}' được tính tự động từ việc, số nhập tay bị bỏ qua", name),
                    "",
                    measure(name, &m.title, "computed"),
                ),
                Some(m) if m.scope == "person" => self.d.add_ref(
                    "DAT05",
                    fp.clone(),
                    "measures",
                    &format!("measure '{}' là số của từng người, phải ghi trong person_measures", name),
                    "",
                    measure(name, &m.title, "person"),
                ),
                _ => {}
            }
        }
        for pid in data.person_measures.keys() {
            if !self.people.contains_key(pid.as_str()) {
                let msg = format!("không có người '{}' trong people", pid);
                self.d.add_ref("DAT05", fp.clone(), "person_measures", &msg, "", person(pid, "", "person_measures"));
            }
        }
        for sid in data.reviews.keys() {
            if sid != "org" && !self.people.contains_key(sid.as_str()) {
                let msg = format!("không có người '{}' trong people", sid);
                self.d.add_ref("DAT05", fp.clone(), "reviews", &msg, "", person(sid, "", "reviews"));
            }
        }
        let mut seen = std::collections::HashSet::new();
        for p in &data.people {
            if !seen.insert(p.id.as_str()) {
                let msg = format!("id '{}' xuất hiện hai lần", p.id);
                self.d.add_ref("DAT01", fp.clone(), "people", &msg, "", person(&p.id, &p.name, "id"));
            }
            if !matches!(p.scope.as_str(), "" | "none" | "unit" | "pct" | "all") {
                let msg = format!("{}: scope '{}' không hợp lệ (none | unit | pct | all)", p.id, p.scope);
                self.d.add_ref("DAT01", fp.clone(), "people", &msg, "", person(&p.id, &p.name, "scope"));
            }
        }
        let mut codes = std::collections::HashSet::new();
        for t in &data.tasks {
            if !codes.insert(t.code.as_str()) {
                let msg = format!("mã việc '{}' xuất hiện hai lần", t.code);
                self.d.add_ref("DAT01", fp.clone(), "tasks", &msg, "", task(t, "code"));
            }
            if !matches!(t.status.as_str(), "new" | "doing" | "done" | "paused" | "cancelled") {
                let msg = format!("{}: status '{}' không hợp lệ (new | doing | done | paused | cancelled)", t.code, t.status);
                self.d.add_ref("DAT01", fp.clone(), "tasks", &msg, "", task(t, "status"));
            }
            if t.status == "done" && t.done.is_none() {
                let msg = format!("{}: đã xong, chưa ghi ngày xong", t.code);
                self.d.add_ref("DAT06", fp.clone(), "tasks", &msg, "", task(t, "done"));
            }
            if t.due.is_none() {
                self.d.add_ref("DAT01", fp.clone(), "tasks", &format!("{}: thiếu hạn (due)", t.code), "", task(t, "due"));
            }
        }
    }

    fn evaluate(&mut self, ev: &'a Eval, s: &Subject<'a>) -> EvalResult {
        let name = match s.person {
            Some(p) => p.name.clone(),
            None => {
                if ev.title.is_empty() {
                    ev.name.clone()
                } else {
                    ev.title.clone()
                }
            }
        };
        let mut res = EvalResult {
            subject: s.id.clone(),
            name,
            title: String::new(),
            unit: String::new(),
            template: ev.name.clone(),
            score: None,
            coverage: 0.0,
            grade: String::new(),
            capped_from: String::new(),
            parts: Vec::new(),
            watch: Vec::new(),
        };
        let subj = s.id.clone();
        let mut parts = Vec::new();
        for p in &ev.parts {
            let mut pr = PartResult {
                name: p.name.clone(),
                title: p.title.clone(),
                weight: p.weight,
                score: None,
                mode: String::new(),
                items: Vec::new(),
                note: String::new(),
                note_ref: None,
            };
            if let Some(rv) = &p.review {
                pr.mode = "review".into();
                let r = self.review_score(rv, s, &p.name, &p.title, &p.pos);
                let err = r.as_ref().err().cloned();
                self.report(&err, &subj);
                match r {
                    Ok(v) => pr.score = Some(v),
                    Err(e) => {
                        pr.note = e.msg;
                        pr.note_ref = e.r#ref;
                    }
                }
            } else {
                pr.mode = "kpis".into();
                let mut scores: HashMap<String, Option<f64>> = HashMap::new();
                let mut items = Vec::new();
                for it in &p.items {
                    let ir = self.score_item(it, s, &subj);
                    scores.insert(self.pkg.kpi(&it.kpi).name.clone(), ir.score);
                    items.push(Weighted { w: it.weight, s: ir.score });
                    pr.items.push(ir);
                }
                if let Some(se) = &p.score {
                    pr.mode = "score".into();
                    let mut c = Ctx::new(self.pkg, s);
                    c.part = Some(&scores);
                    let r = self.eval(se, &c);
                    let err = r.as_ref().err().cloned();
                    self.report(&err, &subj);
                    match r {
                        Err(e) => {
                            pr.note = e.msg;
                            pr.note_ref = e.r#ref;
                        }
                        Ok(v) if v.missing() => pr.note = "các KPI trong công thức chưa có điểm".into(),
                        Ok(v) => pr.score = Some(v.n()),
                    }
                } else {
                    pr.score = self.aggregate(&items).0;
                }
            }
            parts.push(Weighted { w: p.weight, s: pr.score });
            res.parts.push(pr);
        }
        for r in &ev.watch {
            let owner = self.pkg.pkg(&r.alias);
            let k = owner.kpi_in(r.id);
            let mut wr =
                WatchResult { kpi: k.name.clone(), title: k.title.clone(), value: None, unit: k.unit.to_string(), note: String::new(), note_ref: None };
            if r.alias.is_some() {
                wr.kpi = format!("{}.{}", k.pkg, k.name);
            }
            match self.kpi_value(owner, k, s) {
                Ok(v) => wr.value = Some(v / unit_scale(k.unit.scale)),
                Err(e) => {
                    let e = e.for_kpi(&wr.kpi, &k.title);
                    wr.note = e.msg;
                    wr.note_ref = e.r#ref;
                }
            }
            res.watch.push(wr);
        }
        let (sc, cov) = self.aggregate(&parts);
        res.score = sc;
        // làm tròn 12 chữ số: tổng trọng số 0.3+0.2+… ra 0.9999999999999999 thay vì 1
        res.coverage = (cov * 1e12).round() / 1e12;
        if let (Some(v), Some(g)) = (res.score, &ev.grading) {
            res.grade = self.pkg.grading(g).grade_of(v);
        }
        res
    }

    /// Gộp điểm có trọng số; phần thiếu điểm bị loại và chia lại (coverage cho biết phần được tính).
    fn aggregate(&self, xs: &[Weighted]) -> (Option<f64>, f64) {
        let (mut sum_ws, mut sum_w) = (0.0, 0.0);
        for x in xs {
            if let Some(s) = x.s {
                sum_ws += x.w * s;
                sum_w += x.w;
            }
        }
        if sum_w == 0.0 {
            return (None, 0.0);
        }
        let m = self.pkg.policy.weights_mismatch.as_str();
        if m == "bonus" || m == "as_is" {
            return (Some(sum_ws), sum_w);
        }
        (Some(sum_ws / sum_w), sum_w)
    }

    fn score_item(&mut self, it: &'a PartItem, s: &Subject<'a>, subj: &str) -> ItemResult {
        let owner = self.pkg.pkg(&it.kpi.alias);
        let k = owner.kpi_in(it.kpi.id);
        let mut ir = ItemResult {
            kpi: k.name.clone(),
            title: k.title.clone(),
            mode: k.mode.clone(),
            value: None,
            unit: k.unit.to_string(),
            level: 0,
            score: None,
            weight: it.weight,
            note: String::new(),
            note_ref: None,
            terms: Vec::new(),
            threshold: None,
        };
        if it.kpi.alias.is_some() {
            ir.kpi = format!("{}.{}", k.pkg, k.name);
        }
        if !k.scorable {
            ir.note = "KPI lỗi định nghĩa".into();
            return ir;
        }
        if k.mode == "review" {
            let r = self.review_score(k.review.as_ref().unwrap(), s, &k.name, &k.title, &it.pos).map_err(|e| e.for_kpi(&ir.kpi, &k.title));
            let err = r.as_ref().err().cloned();
            self.report(&err, subj);
            match r {
                Err(e) => {
                    ir.note = e.msg;
                    ir.note_ref = e.r#ref;
                }
                Ok(v) => ir.score = Some(v),
            }
            return ir;
        }
        let r = self.kpi_value(owner, k, s);
        ir.terms = self.terms(owner, k, s);
        let v = match r {
            Ok(v) => v,
            Err(e) => {
                let e = e.for_kpi(&ir.kpi, &k.title);
                self.report(&Some(e.clone()), subj);
                ir.note = e.msg;
                ir.note_ref = e.r#ref;
                return ir;
            }
        };
        ir.value = Some(v / unit_scale(k.unit.scale));
        match k.mode.as_str() {
            "levels" => {
                let (lvl, sc) = score_value(k, v);
                ir.level = lvl;
                ir.score = Some(sc);
                ir.threshold = threshold(k, v);
            }
            "score" => {
                let mut c = Ctx::new(owner, s);
                c.kpi = Some(k);
                c.value = v;
                c.target = k.target;
                if k.target_input {
                    match self.target(k, s, &it.pos) {
                        Ok(t) => c.target = Some(t),
                        Err(te) => {
                            let te = te.for_kpi(&ir.kpi, &k.title);
                            self.report(&Some(te.clone()), subj);
                            ir.note = te.msg;
                            ir.note_ref = te.r#ref;
                            return ir;
                        }
                    }
                }
                match self.eval(k.score_expr.as_ref().unwrap(), &c) {
                    Err(e) => {
                        let e = e.for_kpi(&ir.kpi, &k.title);
                        self.report(&Some(e.clone()), subj);
                        ir.note = e.msg;
                        ir.note_ref = e.r#ref;
                        return ir;
                    }
                    Ok(sv) => {
                        ir.score = Some(sv.n());
                        if let Some(sc) = &k.scale {
                            ir.level = level_of_score(sc, sv.n());
                        }
                    }
                }
            }
            _ => {}
        }
        ir
    }

    /// Các số thành phần của công thức KPI — mỗi phép tính trên tập việc (count, sum, mean, min,
    /// max), mỗi measure, plan()/prev() và KPI được tham chiếu — theo thứ tự xuất hiện, không lặp.
    /// Số không tính được thì không có value.
    fn terms(&mut self, owner: &'a Package, k: &'a crate::program::Kpi, s: &Subject<'a>) -> Vec<Term> {
        let Some(f) = &k.formula else { return Vec::new() };
        let mut nodes: Vec<(&'a Expr, Unit)> = Vec::new();
        let c = Ctx::new(owner, s);
        self.term_nodes(f, &c, owner, &mut nodes);
        let mut out: Vec<Term> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (x, unit) in nodes {
            let label = crate::words::words(owner, x);
            if !seen.insert(label.clone()) {
                continue;
            }
            let mut t = Term { label, value: None, unit: unit.to_string() };
            if unit.dim.dimensionless() && unit.scale == 1.0 {
                t.unit = String::new(); // số trơn (vd tổng hệ số)
            }
            if let Ok(v) = self.eval(x, &c) {
                if !v.missing() {
                    t.value = Some(v.n() / unit_scale(unit.scale));
                }
            }
            out.push(t);
        }
        out
    }

    fn term_nodes(&self, x: &'a Expr, c: &Ctx<'a, '_>, owner: &'a Package, out: &mut Vec<(&'a Expr, Unit)>) {
        match x {
            Expr::Paren(n) => self.term_nodes(&n.x, c, owner, out),
            Expr::Unary(n) => self.term_nodes(&n.x, c, owner, out),
            Expr::Binary(n) => {
                self.term_nodes(&n.x, c, owner, out);
                self.term_nodes(&n.y, c, owner, out);
            }
            Expr::Ident(_) | Expr::Selector(_) => match self.lookup_decl(x, c) {
                Some((p, DeclRef::Measure(i))) => out.push((x, p.measures[i].unit.clone())),
                Some((p, DeclRef::Kpi(i))) => out.push((x, p.kpis[i].unit.clone())),
                _ => {}
            },
            Expr::Call(n) => {
                if let Expr::Selector(_) = &n.fun {
                    if self.lookup_decl(&n.fun, c).is_none() {
                        if let Some(dim) = owner.term_dims.get(&n.lparen) {
                            out.push((x, term_unit(dim)));
                        }
                        return;
                    }
                }
                if let Expr::Ident(id) = &n.fun {
                    if id.name == "plan" || id.name == "prev" {
                        if let Some((p, DeclRef::Measure(i))) = n.args.first().and_then(|a| self.lookup_decl(a, c)) {
                            out.push((x, p.measures[i].unit.clone()));
                        }
                        return;
                    }
                }
                for a in &n.args {
                    self.term_nodes(a, c, owner, out);
                }
            }
            _ => {}
        }
    }

    fn target(&self, k: &crate::program::Kpi, s: &Subject<'a>, pos: &Pos) -> Result<f64, Undef> {
        let tref = || Ref { kind: "target".into(), name: k.name.clone(), title: k.title.clone(), ..Ref::default() };
        let Some(q) = self.data.targets.get(&s.id).and_then(|x| x.get(&k.name)) else {
            return Err(undef(
                "DAT02",
                format!("KPI '{}' có target = input nhưng chưa có mục tiêu cho '{}' (targets.{}.{})", k.name, s.id, s.id, k.name),
                pos.clone(),
            )
            .with(tref()));
        };
        self.pkg
            .units
            .quantity(&q.raw, &k.unit)
            .map_err(|msg| undef("DAT01", format!("target của '{}': {}", k.name, msg), self.data.pos(q.line)).with(tref()))
    }

    /// Kiểm tra các dòng limit của grading trên những người được xếp loại cùng grading.
    fn quota(&mut self, r: &Report) {
        let mut groups: Vec<(GradingRef, Vec<&EvalResult>)> = Vec::new();
        let tpl: HashMap<&str, &Eval> = self.pkg.templates.iter().map(|t| (t.name.as_str(), t)).collect();
        for p in &r.people {
            if let Some(t) = tpl.get(p.template.as_str()) {
                if let (Some(g), false) = (&t.grading, p.grade.is_empty()) {
                    match groups.iter_mut().find(|(gr, _)| gr == g) {
                        Some((_, v)) => v.push(p),
                        None => groups.push((g.clone(), vec![p])),
                    }
                }
            }
        }
        for (gref, people) in groups {
            let g = self.pkg.grading(&gref);
            let mut count: HashMap<&str, usize> = HashMap::new();
            for p in &people {
                *count.entry(p.grade.as_str()).or_insert(0) += 1;
            }
            for l in &g.limits {
                let n_of = count.get(l.of.as_str()).copied().unwrap_or(0);
                let n_grade = count.get(l.grade.as_str()).copied().unwrap_or(0);
                let allowed = (l.ratio * n_of as f64 + 1e-9).floor() as usize;
                if n_grade > allowed {
                    let mut names: Vec<&str> = people.iter().filter(|p| p.grade == l.grade).map(|p| p.name.as_str()).collect();
                    names.sort();
                    let msg = format!(
                        "{} người '{}' ({}) nhưng chỉ được tối đa {} × {} '{}' = {}",
                        n_grade,
                        l.grade,
                        names.join(", "),
                        pct(l.ratio),
                        n_of,
                        l.of,
                        allowed
                    );
                    self.d.add(
                        "QTA01",
                        l.pos.clone(),
                        &format!("grading {}", g.name),
                        &msg,
                        "Cấp có thẩm quyền chọn người giữ mức này; bộ chấm điểm không tự hạ loại.",
                    );
                }
            }
        }
    }
}

/// Ngưỡng gần nhất ≤ v và ngưỡng gần nhất > v (theo giá trị số), kèm tên mức mà mỗi ngưỡng mở ra.
fn threshold(k: &crate::program::Kpi, v: f64) -> Option<Threshold> {
    let sc = k.scale.as_ref()?;
    if k.thresholds.is_empty() {
        return None;
    }
    let mut t = Threshold { below: None, above: None };
    let us = unit_scale(k.unit.scale);
    for (i, &b) in k.thresholds.iter().enumerate() {
        let mark = ThresholdMark { value: b / us, level_name: sc.levels[i + 1].name.clone() };
        if b <= v + 1e-12 {
            if t.below.as_ref().map_or(true, |x| b > x.value * us) {
                t.below = Some(mark);
            }
        } else if t.above.as_ref().map_or(true, |x| b < x.value * us) {
            t.above = Some(mark);
        }
    }
    Some(t)
}

/// Đơn vị hiển thị của một phép tính trên tập việc: task, ngày (thời gian), hoặc đơn vị gốc.
fn term_unit(d: &Dim) -> Unit {
    if *d == Dim::one("time") {
        return builtin("day").unwrap();
    }
    if d.dimensionless() {
        return builtin("1").unwrap();
    }
    Unit::new(d.clone(), 1.0, &d.to_string())
}

fn unit_scale(s: f64) -> f64 {
    if s == 0.0 {
        1.0
    } else {
        s
    }
}

// ───────────────────────── in báo cáo ─────────────────────────

fn pct_opt(v: Option<f64>) -> String {
    match v {
        None => "—".into(),
        Some(v) => fmt_num(v * 100.0, 1) + "%",
    }
}

fn cut(s: &str, n: usize) -> String {
    let r: Vec<char> = s.chars().collect();
    if r.len() <= n {
        return s.to_string();
    }
    r[..n - 1].iter().collect::<String>() + "…"
}

fn pad(s: &str, n: usize) -> String {
    let l = s.chars().count();
    if l >= n {
        return s.to_string();
    }
    s.to_string() + &" ".repeat(n - l)
}

fn lpad(s: &str, n: usize) -> String {
    let l = s.chars().count();
    if l >= n {
        return s.to_string();
    }
    " ".repeat(n - l) + s
}

fn coverage(r: &EvalResult) -> String {
    if r.score.is_some() && r.coverage < 0.9999 {
        return format!("  (chỉ tính trên {} trọng số)", fmt_num(r.coverage * 100.0, 1) + "%");
    }
    String::new()
}

fn quote_if(s: &str) -> String {
    if s.is_empty() {
        String::new()
    } else {
        format!("\"{}\"", s)
    }
}

fn write_parts(b: &mut String, r: &EvalResult) {
    for p in &r.parts {
        let note = if p.note.is_empty() { String::new() } else { format!("  ({})", p.note) };
        b.push_str(&format!(
            "   ▸ {} {} — trọng số {} — {}{}\n",
            p.name,
            quote_if(&p.title),
            fmt_num(p.weight * 100.0, 1) + "%",
            pct_opt(p.score),
            note
        ));
        for it in &p.items {
            let v = match it.value {
                Some(x) => format!("{} {}", fmt_num(x, 2), it.unit),
                None => "—".into(),
            };
            let lvl = if it.level > 0 { format!("mức {}", it.level) } else { String::new() };
            let extra = if it.score.is_none() && !it.note.is_empty() { format!("   ({})", cut(&it.note, 70)) } else { String::new() };
            b.push_str(&format!(
                "       {}{}{}{}{}{}{}\n",
                pad(&cut(&it.kpi, 22), 23),
                pad(&cut(&it.title, 34), 35),
                lpad(&cut(&v, 18), 19),
                lpad(&lvl, 7),
                lpad(&pct_opt(it.score), 9),
                lpad(&(fmt_num(it.weight * 100.0, 1) + "%"), 8),
                extra
            ));
        }
    }
}

impl Report {
    /// Báo cáo dạng chữ. `detail`: in chi tiết người có id này ("all" = tất cả).
    pub fn text(&self, detail: &str) -> String {
        let mut b = String::new();
        let line = "═".repeat(104);
        b.push_str(&format!("{}\n KẾT QUẢ KPI — gói {} — kỳ {}\n{}\n", line, self.package, self.period, line));
        if !self.params.is_empty() {
            let ps: Vec<String> = self
                .params
                .iter()
                .map(|p| {
                    let mut s = format!("{} = {}", p.name, p.value);
                    if p.overridden {
                        s += " (truyền vào)";
                    }
                    s
                })
                .collect();
            b.push_str(&format!("Tham số: {}\n", ps.join(" · ")));
        }
        if let Some(o) = &self.org {
            b.push_str(&format!("\n1. TỔ CHỨC — {}: {} → {}{}\n", o.name, pct_opt(o.score), o.grade, coverage(o)));
            write_parts(&mut b, o);
        }
        if !self.people.is_empty() {
            b.push_str(&format!("\n2. CÁ NHÂN ({} người)\n", self.people.len()));
            b.push_str(&format!(
                "   {}{}{}{}{}   {}\n",
                pad("Người", 26),
                pad("Chức danh", 10),
                pad("Đơn vị", 8),
                pad("Template", 16),
                lpad("Điểm", 8),
                "Xếp loại"
            ));
            let mut ps: Vec<&EvalResult> = self.people.iter().collect();
            let val = |v: Option<f64>| v.unwrap_or(-1.0);
            ps.sort_by(|a, b| val(b.score).partial_cmp(&val(a.score)).unwrap_or(std::cmp::Ordering::Equal));
            for p in ps {
                let mut g = p.grade.clone();
                if !p.capped_from.is_empty() {
                    g += &format!(" (hạ từ {})", p.capped_from);
                }
                b.push_str(&format!(
                    "   {}{}{}{}{}   {}{}\n",
                    pad(&cut(&p.name, 25), 26),
                    pad(&p.title, 10),
                    pad(&p.unit, 8),
                    pad(&cut(&p.template, 15), 16),
                    lpad(&pct_opt(p.score), 8),
                    g,
                    coverage(p)
                ));
            }
            for p in &self.people {
                if detail == "all" || detail == p.subject {
                    b.push_str(&format!(
                        "\n── {} ({}, {}) — template {}: {} → {}{}\n",
                        p.name,
                        p.title,
                        p.subject,
                        p.template,
                        pct_opt(p.score),
                        p.grade,
                        coverage(p)
                    ));
                    write_parts(&mut b, p);
                }
            }
        }
        b
    }
}
