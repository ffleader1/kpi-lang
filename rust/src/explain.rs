//! Các tập việc mà công thức của một KPI dùng — tương ứng `explain.go`.

use crate::data::Data;
use crate::diag::Diagnostics;
use crate::eval::{Evaluator, Subject};
use crate::program::{Kpi, Package};
use serde::Serialize;
use std::fmt::Write;

/// Một tập việc mà công thức dùng, vd `tasks.where(isOwner && done)` và mã các việc trong đó.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct TaskSet {
    pub expr: String,
    pub tasks: Vec<String>,
}

/// Các tập việc mà công thức của một KPI dùng khi chấm một đối tượng.
/// JSON giống hệt `kpil explain --json` của bản Go.
#[derive(Clone, Debug, Serialize)]
pub struct Explanation {
    pub kpi: String,
    pub subject: String,
    pub sets: Vec<TaskSet>,
    /// Lý do công thức không tính được (thiếu số liệu, chia cho 0…), nếu có.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
}

fn find_kpi<'a>(pkg: &'a Package, name: &str) -> Option<(&'a Package, &'a Kpi)> {
    let (p, n) = match name.split_once('.') {
        Some((alias, rest)) => (pkg.imports.get(alias)?, rest),
        None => (pkg, name),
    };
    p.kpis.iter().find(|k| k.name == n).map(|k| (p, k))
}

/// Các tập việc (theo thứ tự công thức dùng tới) mà KPI `kpi` dùng khi chấm `subject`
/// ("org" hoặc id một người trong số liệu). `kpi` là tên KPI của gói, hoặc "bídanh.Tên" của gói
/// chuẩn (vd "nd335.SoLuong"). Dùng đúng bộ tính của [`score`](crate::score): cùng kỳ, cùng định
/// nghĩa trường việc. Tập "tasks" là mọi việc của kỳ. KPI chấm tay (review) không có tập nào.
pub fn explain(pkg: &Package, data: &Data, kpi: &str, subject: &str) -> Result<Explanation, String> {
    let Some((owner, k)) = find_kpi(pkg, kpi) else {
        return Err(format!("không có KPI '{}'", kpi));
    };
    let person = if subject == "org" {
        None
    } else {
        match data.people.iter().find(|p| p.id == subject) {
            Some(p) => Some(p),
            None => return Err(format!("không có người '{}' trong số liệu", subject)),
        }
    };
    let s = Subject { id: subject.to_string(), person, tasks: data.tasks_in_period() };
    let mut e = Evaluator::new(pkg, data, Diagnostics { list: Vec::new(), policy: Some(pkg.policy.clone()) });
    e.trace = Some(Vec::new());
    let mut note = String::new();
    if k.formula.is_some() {
        if let Err(u) = e.kpi_value(owner, k, &s) {
            note = u.msg;
        }
    }
    Ok(Explanation { kpi: kpi.to_string(), subject: subject.to_string(), sets: e.trace.take().unwrap_or_default(), note })
}

impl Explanation {
    /// Dạng chữ (lệnh `kpil explain`).
    pub fn text(&self) -> String {
        let mut b = String::new();
        let _ = writeln!(b, "KPI {} — {}", self.kpi, self.subject);
        if self.sets.is_empty() {
            b.push_str("(công thức không dùng tập việc nào)\n");
        }
        for s in &self.sets {
            let _ = write!(b, "• {} → {} việc", s.expr, s.tasks.len());
            if !s.tasks.is_empty() {
                let _ = write!(b, ": {}", s.tasks.join(", "));
            }
            b.push('\n');
        }
        if !self.note.is_empty() {
            let _ = writeln!(b, "Không tính được: {}", self.note);
        }
        b
    }
}
