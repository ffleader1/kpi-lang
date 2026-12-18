//! Test `explain` và tham số gói chuẩn trong báo cáo — tương ứng `explain_test.go`.

use kpil::report::EvalResult;
use kpil::{compile_files, compile_source, explain, load_data, load_data_file, score, Data, Options, Package, Severity};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn acme() -> (Package, Data) {
    let dir = root().join("examples/acme");
    let mut files: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().map(|x| x == "kpil").unwrap_or(false))
        .map(|p| p.display().to_string())
        .collect();
    files.sort();
    let (pkg, d) = compile_files(&files, &Options::default());
    assert_eq!(d.count(Severity::Error), 0, "{:?}", d.list);
    let data = load_data_file(dir.join("data_2026.yaml").to_str().unwrap()).unwrap();
    (pkg, data)
}

fn item_value(r: &EvalResult, kpi: &str) -> Option<f64> {
    r.parts.iter().flat_map(|p| p.items.iter()).find(|it| it.kpi == kpi).and_then(|it| it.value)
}

/// Explain dùng đúng bộ tính của score: số việc trong các tập khớp với giá trị KPI.
#[test]
fn explain_matches_score() {
    let (pkg, data) = acme();
    let (r, _) = score(&pkg, &data);
    let ex = explain(&pkg, &data, "CriticalOnTime", "org").unwrap();
    assert_eq!(ex.sets.len(), 2, "{:?}", ex.sets);
    assert_eq!(ex.sets[0].expr, "tasks.where(key && done && onTime)");
    assert_eq!(ex.sets[1].expr, "tasks.where(key && !cancelled)");
    let v = item_value(r.org.as_ref().unwrap(), "CriticalOnTime").unwrap();
    let want = 100.0 * ex.sets[0].tasks.len() as f64 / ex.sets[1].tasks.len() as f64;
    assert!((v - want).abs() < 1e-9, "{v} / {want}");
    assert!(ex.sets[0].tasks.iter().all(|c| ex.sets[1].tasks.contains(c)));
    // một người: chỉ việc người đó là người thực hiện chính
    let owner: HashMap<&str, &str> = data.tasks.iter().map(|t| (t.code.as_str(), t.owner.as_str())).collect();
    let ex = explain(&pkg, &data, "Output", "plt-3").unwrap();
    assert_eq!(ex.sets.len(), 2);
    assert!(!ex.sets[1].tasks.is_empty());
    assert!(ex.sets.iter().flat_map(|s| s.tasks.iter()).all(|c| owner[c.as_str()] == "plt-3"));
    assert!(explain(&pkg, &data, "Khong", "org").is_err());
    assert!(explain(&pkg, &data, "Output", "khong-co").is_err());
}

/// Tập rỗng vẫn là [] trong JSON; lỗi tính ghi vào note.
#[test]
fn explain_empty_and_note() {
    let src = "package t\nimport \"kpil/nd335\"\ntemplate T for title == \"CV\" {\n grading = nd335.XepLoai\n part p 100% { use nd335.SoLuong }\n}\n";
    let (pkg, d) = compile_source("a.kpil", src, &Options::default());
    assert_eq!(d.count(Severity::Error), 0, "{:?}", d.list);
    let data = load_data(
        "d.yaml",
        "kpil_data: 2\nperiod: {from: 2026-01-01, to: 2026-12-31}\nas_of: 2026-06-30\npeople:\n  - {id: a, name: A, title: CV, unit: X, scope: none}\ntasks: []\n",
    )
    .unwrap();
    let ex = explain(&pkg, &data, "nd335.SoLuong", "a").unwrap();
    assert_eq!(ex.sets.len(), 2);
    assert!(ex.sets[0].tasks.is_empty() && !ex.note.is_empty());
    assert!(kpil::goenc::to_json(&ex).contains("\"tasks\": []"));
}

/// Báo cáo ghi cả tham số của gói chuẩn đã import (SPEC §9).
#[test]
fn report_lists_std_params() {
    let src = "package t\nimport \"kpil/nd335\"\ntemplate T for title == \"CV\" {\n grading = nd335.XepLoai\n part p 100% { use nd335.ChatLuong }\n}\n";
    let params: BTreeMap<String, String> = [("nd335.mucTruMoiLoi".to_string(), "50%".to_string())].into();
    let (pkg, d) = compile_source("a.kpil", src, &Options { params, ..Default::default() });
    assert_eq!(d.count(Severity::Error), 0, "{:?}", d.list);
    let data = load_data("d.yaml", "kpil_data: 2\nperiod: {from: 2026-01-01, to: 2026-12-31}\nas_of: 2026-06-30\npeople: []\ntasks: []\n").unwrap();
    let (r, _) = score(&pkg, &data);
    assert!(r.params.iter().any(|p| p.name == "nd335.mucTruMoiLoi" && p.value == "50%" && p.overridden), "{:?}", r.params);
    assert!(r.params.iter().any(|p| p.name == "nd335.mucTruMoiLanCham" && !p.overridden), "{:?}", r.params);
}

/// coverage đủ trọng số là đúng 1, không phải 0.9999999999999999.
#[test]
fn coverage_rounded() {
    let (pkg, data) = acme();
    let (r, _) = score(&pkg, &data);
    for x in r.org.iter().chain(r.people.iter()) {
        assert!(x.coverage == 1.0 || x.coverage <= 0.999999, "{}: coverage {}", x.subject, x.coverage);
    }
}
