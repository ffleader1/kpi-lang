//! Dạng trung gian (IR, §12) — tương ứng `ir.go`.
//!
//! IR là dạng đã kiểm tra của một bộ KPI để chương trình viết bằng ngôn ngữ khác dùng mà không
//! phải tự cài parser và bộ kiểm tra. JSON/YAML giống hệt `kpil ir` của bản Go.

use crate::program::{Eval, Kpi, Meta, Package};
use crate::report::null_if_empty;
use crate::syntax::{expr_string, Expr};
use crate::units::{Unit, UnitTable};
use serde::Serialize;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

fn is_false(v: &bool) -> bool {
    !*v
}

fn none_or_empty<K, V>(m: &Option<BTreeMap<K, V>>) -> bool {
    m.as_ref().map(|x| x.is_empty()).unwrap_or(true)
}

#[derive(Clone, Debug, Serialize)]
pub struct Ir {
    #[serde(rename = "kpil_ir")]
    pub version: String,
    pub package: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub units: Vec<IrUnit>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<IrParam>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub measures: Vec<IrMeasure>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub kpis: Vec<IrKpi>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub scales: Vec<IrScale>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gradings: Vec<IrGrading>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub org: Option<IrEval>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub templates: Vec<IrEval>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub docs: Vec<IrDoc>,
    /// v5: loại đối tượng được chấm, theo thứ tự khai báo
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub subjects: Vec<IrSubject>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub std: BTreeMap<String, Ir>,
}

/// Một văn bản căn cứ.
#[derive(Clone, Debug, Serialize)]
pub struct IrDoc {
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub number: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub url: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// Một loại đối tượng được chấm (v5).
#[derive(Clone, Debug, Serialize)]
pub struct IrSubject {
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub what: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kind: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub map: String,
}

/// Một căn cứ: tên doc và vị trí trong văn bản.
#[derive(Clone, Debug, Serialize)]
pub struct IrBasis {
    pub doc: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub at: String,
}

fn basis_ir(m: &Meta) -> Vec<IrBasis> {
    m.basis.iter().map(|b| IrBasis { doc: b.doc.clone(), at: b.at.clone() }).collect()
}

#[derive(Clone, Debug, Serialize)]
pub struct IrUnit {
    pub name: String,
    pub dim: BTreeMap<String, i64>,
    pub scale: f64,
    /// v5: tên đọc (chỉ trong danh sách units)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct IrParam {
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// "bool" cho tham số có/không; trống = số
    #[serde(rename = "type", skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// số (đơn vị gốc) hoặc true/false
    pub value: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<IrUnit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub what: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub basis: Vec<IrBasis>,
}

#[derive(Clone, Debug, Serialize)]
pub struct IrMeasure {
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    pub unit: IrUnit,
    pub input: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Value>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub every: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
    pub evidence: String,
    pub scope: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub agg: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub what: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub basis: Vec<IrBasis>,
    /// v4: from = feed("…")
    #[serde(skip_serializing_if = "String::is_empty")]
    pub feed: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct IrKpi {
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub formula: Option<Value>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub formula_text: String,
    pub unit: IrUnit,
    pub mode: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub direction: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub scale: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub thresholds: Vec<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<f64>,
    #[serde(skip_serializing_if = "is_false")]
    pub target_input: bool,
    #[serde(skip_serializing_if = "none_or_empty")]
    pub review: Option<BTreeMap<String, f64>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub descriptions: Vec<String>,
    #[serde(skip_serializing_if = "is_false")]
    pub person_only: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub formula_words: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub what: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub basis: Vec<IrBasis>,
}

#[derive(Clone, Debug, Serialize)]
pub struct IrScale {
    pub name: String,
    pub step: f64,
    #[serde(rename = "target_level")]
    pub target: i64,
    #[serde(serialize_with = "null_if_empty")]
    pub levels: Vec<IrLevel>,
}

#[derive(Clone, Debug, Serialize)]
pub struct IrLevel {
    pub name: String,
    #[serde(rename = "from")]
    pub lo: f64,
    #[serde(rename = "to")]
    pub hi: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct IrGrading {
    pub name: String,
    #[serde(serialize_with = "null_if_empty")]
    pub grades: Vec<IrGrade>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub limits: Vec<IrLimit>,
}

#[derive(Clone, Debug, Serialize)]
pub struct IrGrade {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct IrLimit {
    pub grade: String,
    pub ratio: f64,
    pub of: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct IrEval {
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selector: Option<Value>,
    pub grading: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub capped_by: String,
    #[serde(serialize_with = "null_if_empty")]
    pub parts: Vec<IrPart>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub watch: Vec<String>,
    /// v5
    #[serde(skip_serializing_if = "String::is_empty")]
    pub subject: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct IrPart {
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    pub weight: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<Value>,
    #[serde(skip_serializing_if = "none_or_empty")]
    pub review: Option<BTreeMap<String, f64>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub kpis: Vec<IrPartKpi>,
    #[serde(rename = "local_kpis", skip_serializing_if = "Vec::is_empty")]
    pub local: Vec<IrKpi>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub what: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub basis: Vec<IrBasis>,
}

#[derive(Clone, Debug, Serialize)]
pub struct IrPartKpi {
    /// tên KPI, hoặc gói.tên
    #[serde(rename = "ref")]
    pub reference: String,
    pub weight: f64,
}

fn unit_scale(u: &Unit) -> f64 {
    if u.scale == 0.0 {
        1.0
    } else {
        u.scale
    }
}

fn ir_unit(u: &Unit) -> IrUnit {
    IrUnit { name: u.to_string(), dim: u.dim.map().clone(), scale: unit_scale(u), title: String::new() }
}

/// Mảng của Go: slice rỗng (nil) ra `null` trong JSON.
fn arr(v: Vec<Value>) -> Value {
    if v.is_empty() {
        Value::Null
    } else {
        Value::Array(v)
    }
}

/// Cây biểu thức dạng dữ liệu (§12): {num} {str} {bool} {ref} {list} {op, args} {call, args}
/// {method, recv, args}. Khóa xếp theo bảng chữ cái như map của Go.
pub fn expr_ir(e: &Expr, units: &UnitTable) -> Value {
    match e {
        Expr::Number(x) => {
            let mut v = x.value;
            if x.percent {
                v /= 100.0;
            } else if let Some(ue) = &x.unit {
                if let Ok(u) = units.from_expr(ue) {
                    v *= u.scale;
                }
            }
            json!({ "num": v })
        }
        Expr::Str(x) => json!({ "str": x.value }),
        Expr::Bool(x) => json!({ "bool": x.value }),
        Expr::Ident(x) => json!({ "ref": x.name }),
        Expr::Selector(_) => json!({ "ref": expr_string(e) }),
        Expr::Paren(x) => expr_ir(&x.x, units),
        Expr::Unary(x) => {
            let mut m = Map::new();
            m.insert("args".into(), arr(vec![expr_ir(&x.x, units)]));
            m.insert("op".into(), Value::String(x.op.as_str().into()));
            Value::Object(m)
        }
        Expr::Binary(x) => {
            let mut m = Map::new();
            m.insert("args".into(), arr(vec![expr_ir(&x.x, units), expr_ir(&x.y, units)]));
            m.insert("op".into(), Value::String(x.op.as_str().into()));
            Value::Object(m)
        }
        Expr::List(x) => {
            let mut m = Map::new();
            m.insert("list".into(), arr(x.elems.iter().map(|el| expr_ir(el, units)).collect()));
            Value::Object(m)
        }
        Expr::Call(x) => {
            let a = arr(x.args.iter().map(|el| expr_ir(el, units)).collect());
            let mut m = Map::new();
            m.insert("args".into(), a);
            if let Expr::Selector(sel) = &x.fun {
                m.insert("method".into(), Value::String(sel.sel.name.clone()));
                m.insert("recv".into(), expr_ir(&sel.x, units));
            } else {
                m.insert("call".into(), Value::String(expr_string(&x.fun)));
                // giữ thứ tự khóa như Go: args, call
            }
            Value::Object(m)
        }
        Expr::Map(_) | Expr::Range(_) => Value::Null,
    }
}

fn opt_expr_ir(e: &Option<Expr>, units: &UnitTable) -> Option<Value> {
    e.as_ref().map(|x| expr_ir(x, units))
}

fn kpi_ir(k: &Kpi, owner: &Package) -> IrKpi {
    let u = &owner.units;
    IrKpi {
        name: k.name.clone(),
        title: k.title.clone(),
        formula: opt_expr_ir(&k.formula, u),
        formula_text: k.formula.as_ref().map(expr_string).unwrap_or_default(),
        unit: ir_unit(&k.unit),
        mode: k.mode.clone(),
        direction: k.direction.clone(),
        scale: k.scale.as_ref().map(|s| s.name.clone()).unwrap_or_default(),
        thresholds: k.thresholds.clone(),
        score: opt_expr_ir(&k.score_expr, u),
        target: k.target,
        target_input: k.target_input,
        review: k.review.as_ref().map(|r| r.weights.clone()),
        descriptions: k.descr.clone(),
        person_only: k.person_only,
        formula_words: k.formula.as_ref().map(|f| crate::words::words(owner, f)).unwrap_or_default(),
        what: k.meta.what.clone(),
        note: k.note.clone(),
        source: k.source.clone(),
        basis: basis_ir(&k.meta),
    }
}

fn eval_ir(ev: &Eval, pkg: &Package) -> IrEval {
    let mut x = IrEval {
        name: ev.name.clone(),
        title: ev.title.clone(),
        selector: opt_expr_ir(&ev.selector, &pkg.units),
        grading: String::new(),
        capped_by: ev.capped_by.clone(),
        parts: Vec::new(),
        watch: Vec::new(),
        subject: ev.subject.clone(),
    };
    if let Some(gr) = &ev.grading {
        let g = pkg.grading(gr);
        x.grading = g.name.clone();
        if g.pkg != pkg.name {
            x.grading = format!("{}.{}", g.pkg, g.name);
        }
    }
    for p in &ev.parts {
        let mut ip = IrPart {
            name: p.name.clone(),
            title: p.title.clone(),
            weight: p.weight,
            score: opt_expr_ir(&p.score, &pkg.units),
            review: p.review.as_ref().map(|r| r.weights.clone()),
            kpis: Vec::new(),
            local: Vec::new(),
            what: p.meta.what.clone(),
            note: p.meta.note.clone(),
            basis: basis_ir(&p.meta),
        };
        for it in &p.items {
            let owner = pkg.pkg(&it.kpi.alias);
            let k = owner.kpi_in(it.kpi.id);
            let reference = if it.kpi.alias.is_some() { format!("{}.{}", k.pkg, k.name) } else { k.name.clone() };
            if k.local {
                ip.local.push(kpi_ir(k, owner));
            }
            ip.kpis.push(IrPartKpi { reference, weight: it.weight });
        }
        x.parts.push(ip);
    }
    for r in &ev.watch {
        let owner = pkg.pkg(&r.alias);
        let k = owner.kpi_in(r.id);
        x.watch.push(if r.alias.is_some() { format!("{}.{}", k.pkg, k.name) } else { k.name.clone() });
    }
    x
}

/// Dựng IR của một gói đã kiểm tra (gồm cả các gói chuẩn được import).
pub fn build_ir(pkg: &Package) -> Ir {
    let mut ir = Ir {
        version: "3".into(),
        package: pkg.name.clone(),
        imports: Vec::new(),
        units: Vec::new(),
        params: Vec::new(),
        measures: Vec::new(),
        kpis: Vec::new(),
        scales: Vec::new(),
        gradings: Vec::new(),
        org: None,
        templates: Vec::new(),
        docs: Vec::new(),
        subjects: Vec::new(),
        std: BTreeMap::new(),
    };
    for (name, u) in pkg.units.custom() {
        let mut x = ir_unit(&Unit::new(u.dim.clone(), u.scale, name));
        x.title = pkg.unit_titles.get(name).cloned().unwrap_or_default();
        ir.units.push(x);
    }
    for p in &pkg.params {
        ir.params.push(IrParam {
            name: p.name.clone(),
            title: p.title.clone(),
            kind: if p.is_bool { "bool".into() } else { String::new() },
            value: if p.is_bool { Value::Bool(p.bool_value) } else { json!(p.value) },
            unit: if p.is_bool { None } else { Some(ir_unit(&p.unit)) },
            min: p.lo,
            max: p.hi,
            what: p.meta.what.clone(),
            note: p.meta.note.clone(),
            basis: basis_ir(&p.meta),
        });
    }
    for m in &pkg.measures {
        ir.measures.push(IrMeasure {
            name: m.name.clone(),
            title: m.title.clone(),
            unit: ir_unit(&m.unit),
            input: m.input,
            from: opt_expr_ir(&m.from, &pkg.units),
            every: m.every.clone(),
            source: m.source.clone(),
            evidence: m.evidence.clone(),
            scope: m.scope.clone(),
            agg: if m.input || !m.feed.is_empty() { m.agg.clone() } else { String::new() },
            what: m.meta.what.clone(),
            note: m.meta.note.clone(),
            basis: basis_ir(&m.meta),
            feed: m.feed.clone(),
        });
    }
    for k in &pkg.kpis {
        ir.kpis.push(kpi_ir(k, pkg));
    }
    for s in &pkg.scales {
        ir.scales.push(IrScale {
            name: s.name.clone(),
            step: s.step,
            target: s.target + 1,
            levels: s.levels.iter().map(|l| IrLevel { name: l.name.clone(), lo: l.lo, hi: l.hi }).collect(),
        });
    }
    for g in &pkg.gradings {
        ir.gradings.push(IrGrading {
            name: g.name.clone(),
            grades: g.grades.iter().map(|gr| IrGrade { name: gr.name.clone(), from: if gr.from > -1e300 { Some(gr.from) } else { None } }).collect(),
            limits: g.limits.iter().map(|l| IrLimit { grade: l.grade.clone(), ratio: l.ratio, of: l.of.clone() }).collect(),
        });
    }
    if let Some(o) = &pkg.org {
        ir.org = Some(eval_ir(o, pkg));
    }
    for t in &pkg.templates {
        ir.templates.push(eval_ir(t, pkg));
    }
    for d in &pkg.docs {
        ir.docs.push(IrDoc {
            name: d.name.clone(),
            title: d.title.clone(),
            number: d.number.clone(),
            url: d.url.clone(),
            note: d.note.clone(),
        });
    }
    for st in &pkg.subjects {
        ir.subjects.push(IrSubject {
            name: st.name.clone(),
            title: st.title.clone(),
            what: st.meta.what.clone(),
            note: st.meta.note.clone(),
            kind: st.kind.clone(),
            map: st.map.clone(),
        });
    }
    for (alias, p) in &pkg.imports {
        ir.imports.push(alias.clone());
        ir.std.insert(alias.clone(), build_ir(p));
    }
    ir
}
