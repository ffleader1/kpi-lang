//! Test thư viện — tương ứng `kpil_test.go` (phần kiểm tra; phần chấm điểm/IR ở các tệp sau).

use kpil::scoring::verify_scoring;
use kpil::units::UnitTable;
use kpil::{compile_files, compile_source, rules, std_packages, std_source, Options, Severity};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn kpil_files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().map(|x| x == "kpil").unwrap_or(false))
        .map(|p| p.display().to_string())
        .collect();
    v.sort();
    v
}

/// Mỗi thư mục con của examples/ là một gói (trừ ví dụ cố ý sai: errors, sai).
fn example_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(root().join("examples"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && p.file_name().unwrap() != "sai" && p.file_name().unwrap() != "errors")
        .collect();
    out.sort();
    assert!(!out.is_empty(), "không thấy thư mục ví dụ nào");
    out
}

#[test]
fn examples_check_clean() {
    for dir in example_dirs() {
        let (_, d) = compile_files(&kpil_files(&dir), &Options::default());
        for x in &d.list {
            assert!(x.severity < Severity::Warning, "{}: {}", dir.display(), x);
        }
    }
}

fn count_by(list: &[kpil::Diagnostic], with_sev: bool) -> BTreeMap<String, usize> {
    let mut m = BTreeMap::new();
    for x in list {
        let k = if with_sev { format!("{} {}", x.severity.key(), x.code) } else { x.code.clone() };
        *m.entry(k).or_insert(0) += 1;
    }
    m
}

#[test]
fn example_wrong() {
    let sai = root().join("examples/errors/errors.kpil").display().to_string();
    let (_, d) = compile_files(&[sai], &Options::default());
    let want: BTreeMap<String, usize> = [
        ("error CTX01", 1),
        ("error REQ01", 1),
        ("error REQ03", 1),
        ("error REQ05", 1),
        ("error THR01", 1),
        ("error THR02", 1),
        ("error TPL01", 1),
        ("error UNI01", 1),
        ("error UNI02", 1),
        ("error WGT01", 1),
        ("error WGT04", 1),
        ("error WGT05", 1),
        ("warning FRQ01", 1),
        ("warning USE01", 3),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), *v))
    .collect();
    assert_eq!(count_by(&d.list, true), want);
    let scp = root().join("examples/errors/syntax_errors.kpil").display().to_string();
    let (_, d) = compile_files(&[scp], &Options::default());
    let want: BTreeMap<String, usize> = [("SYN01".to_string(), 3), ("SYN02".to_string(), 3)].into_iter().collect();
    assert_eq!(count_by(&d.list, false), want);
}

#[test]
fn param_override_out_of_range() {
    let files = kpil_files(&root().join("examples/acme"));
    let (_, d) = compile_files(&files, &Options::with_params([("orgShare", "120%")]));
    assert_eq!(d.count(Severity::Error), 1, "{:?}", d.list);
    assert_eq!(d.list[0].code, "PAR02");
}

/// Mỗi lần import gói chuẩn là một bản riêng: tham số truyền vào lần trước không rò sang lần sau.
#[test]
fn std_override_does_not_leak() {
    let src = "package t\nimport \"kpil/nd335\"\ntemplate T for title == \"CV\" {\n grading = nd335.XepLoai\n part p 100% { use nd335.ChatLuong }\n}\n";
    let (p1, d) = compile_source("a.kpil", src, &Options::with_params([("nd335.mucTruMoiLoi", "50%")]));
    assert_eq!(d.count(Severity::Error), 0, "{:?}", d.list);
    let (p2, _) = compile_source("a.kpil", src, &Options::default());
    let v1 = p1.imports["nd335"].param("mucTruMoiLoi").unwrap().value;
    let v2 = p2.imports["nd335"].param("mucTruMoiLoi").unwrap().value;
    assert_eq!((v1, v2), (0.5, 0.25));
}

#[test]
fn std_packages_compile() {
    let names = std_packages();
    assert!(!names.is_empty());
    for n in names {
        let src = std_source(n).unwrap();
        let (p, d) = compile_source(&format!("kpil/{}.kpil", n), src, &Options::default());
        assert_eq!(d.count(Severity::Error), 0, "{}: {:?}", n, d.list);
        for k in &p.kpis {
            if k.mode == "levels" {
                assert_eq!(verify_scoring(k), "", "{}.{}", n, k.name);
            }
        }
    }
    // gói nhúng sẵn lấy từ ../packages lúc build, không chép bản thứ hai
    let on_disk = std::fs::read_to_string(root().join("packages/nd335/nd335.kpil")).unwrap();
    assert_eq!(std_source("nd335").unwrap(), on_disk);
}

#[test]
fn units() {
    let ut = UnitTable::new();
    let cases: &[(&str, f64, &str)] = &[
        ("VND", 1.0, "VND"),
        ("hour", 3600.0, "thời gian"),
        ("day", 86400.0, "thời gian"),
        ("km/hour", 1000.0 / 3600.0, "độ dài/thời gian"),
        ("%", 0.01, ""),
        ("m2", 1.0, "độ dài^2"),
        ("kWh/m2", 1.0, "năng lượng/độ dài^2"),
    ];
    for (expr, scale, dim) in cases {
        let u = ut.parse(expr).unwrap_or_else(|e| panic!("{}: {}", expr, e));
        assert!((u.scale - scale).abs() / scale <= 1e-12, "{}: scale {}", expr, u.scale);
        if !dim.is_empty() {
            assert_eq!(u.dim.to_string(), *dim, "{}", expr);
        }
    }
    assert!(ut.parse("VND/employee").is_err(), "employee chưa khai báo mà không lỗi");
}

#[test]
fn rules_table() {
    let mut seen = std::collections::HashSet::new();
    for r in rules() {
        assert!(seen.insert(r.code), "mã {} trùng", r.code);
        assert!(!r.title.is_empty(), "{} thiếu tiêu đề", r.code);
    }
    // mọi mã dùng trong mã nguồn phải có trong bảng luật
    let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut stack = vec![src_dir];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let s = std::fs::read(&p).unwrap();
            for i in 0..s.len().saturating_sub(6) {
                if s[i] == b'"' && s[i + 6] == b'"' {
                    let c = &s[i + 1..i + 6];
                    if c[..3].iter().all(|b| b.is_ascii_uppercase()) && c[3..].iter().all(|b| b.is_ascii_digit()) {
                        let code = std::str::from_utf8(c).unwrap();
                        assert!(seen.contains(code), "mã {} dùng trong {} nhưng không có trong bảng luật", code, p.display());
                    }
                }
            }
        }
    }
}

#[test]
fn policy_changes_severity() {
    let base = "package t\ngrading G {\n \"A\" >= 50%\n \"B\" < 50%\n}\nkpi K {\n formula = tasks.where(done).count() / tasks.count()\n score = value\n}\norg O {\n grading = G\n part p 90% { use K }\n}\n";
    let (_, d) = compile_source("a.kpil", base, &Options::default());
    assert_eq!(d.count(Severity::Error), 1, "mặc định WGT01 là lỗi: {:?}", d.list);
    let (_, d) = compile_source(
        "a.kpil",
        &format!("{}policy {{\n weights_sum_100 = warning\n weights_mismatch = normalize\n}}\n", base),
        &Options::default(),
    );
    assert_eq!((d.count(Severity::Error), d.count(Severity::Warning)), (0, 1), "{:?}", d.list);
    let (_, d) = compile_source(
        "a.kpil",
        &format!("{}policy {{\n weights_sum_100 = off\n weights_mismatch = as_is\n}}\n", base),
        &Options::default(),
    );
    assert!(d.list.is_empty(), "{:?}", d.list);
}

#[test]
fn missing_file_is_pkg01() {
    let (_, d) = compile_files(&["/khong/co/tep.kpil"], &Options::default());
    assert_eq!(d.list.len(), 1);
    assert_eq!(d.list[0].code, "PKG01");
    assert!(d.list[0].message.starts_with("open /khong/co/tep.kpil: "), "{}", d.list[0].message);
}

// ───────────────────────── chấm điểm ─────────────────────────

use kpil::{load_data_file, score};

fn yaml_files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().map(|x| x == "yaml").unwrap_or(false))
        .map(|p| p.display().to_string())
        .collect();
    v.sort();
    v
}

#[test]
fn examples_score() {
    for dir in example_dirs() {
        let (pkg, d) = compile_files(&kpil_files(&dir), &Options::default());
        assert_eq!(d.count(Severity::Error), 0, "{} còn lỗi", dir.display());
        for df in yaml_files(&dir) {
            let data = load_data_file(&df).unwrap_or_else(|e| panic!("{}", e));
            let (r, dd) = score(&pkg, &data);
            assert_eq!(dd.count(Severity::Error), 0, "{}: {:?}", df, dd.list);
            if pkg.org.is_some() {
                assert!(r.org.as_ref().and_then(|o| o.score).is_some(), "{}: tổ chức không có điểm", df);
            }
            for p in &r.people {
                let s = p.score.unwrap_or(-1.0);
                assert!((0.0..=1.2 + 1e-9).contains(&s), "{}: {} có điểm bất thường {:?}", df, p.subject, p.score);
                assert!(!p.grade.is_empty(), "{}: {} chưa được xếp loại", df, p.subject);
            }
            assert!(r.text("all").contains("KẾT QUẢ KPI"));
        }
    }
}

/// Ví dụ acme: đổi 60/40 → 50/50 chỉ bằng tham số, không sửa tệp; kết quả phải đổi theo.
#[test]
fn acme_param_override() {
    let files = kpil_files(&root().join("examples/acme"));
    let data = load_data_file(&root().join("examples/acme/data_2026.yaml").display().to_string()).unwrap();
    let run = |params: &[(&str, &str)]| {
        let (pkg, d) = compile_files(&files, &Options::with_params(params.iter().copied()));
        assert_eq!(d.count(Severity::Error), 0, "{:?}: {:?}", params, d.list);
        score(&pkg, &data).0
    };
    let a = run(&[]);
    let b = run(&[("orgShare", "50%")]);
    assert!(!a.people.is_empty() && a.people.len() == b.people.len());
    let changed = a.people.iter().zip(&b.people).filter(|(x, y)| matches!((x.score, y.score), (Some(p), Some(q)) if (p - q).abs() > 1e-9)).count();
    assert!(changed > 0, "đổi orgShare mà không điểm cá nhân nào thay đổi");
    assert!(b.params.iter().any(|p| p.name == "orgShare" && p.overridden && p.value == "50%"), "{:?}", b.params);
    let c = run(&[("penaltyPerDefect", "100%")]);
    let lower = a.people.iter().zip(&c.people).filter(|(x, y)| matches!((x.score, y.score), (Some(p), Some(q)) if q < p - 1e-9)).count();
    assert!(lower > 0, "tăng mức trừ mỗi lỗi lên 100% mà không ai bị giảm điểm");
}

// ───────────────────────── IR ─────────────────────────

#[test]
fn ir() {
    let files = kpil_files(&root().join("examples/acme"));
    let (pkg, d) = compile_files(&files, &Options::with_params([("orgShare", "50%")]));
    assert_eq!(d.count(Severity::Error), 0, "{:?}", d.list);
    let ir = kpil::build_ir(&pkg);
    let j1 = kpil::goenc::to_json(&ir);
    assert_eq!(j1, kpil::goenc::to_json(&kpil::build_ir(&pkg)), "IR không ổn định giữa hai lần dựng");
    let m: serde_json::Value = serde_json::from_str(&j1).unwrap();
    for k in ["kpil_ir", "package", "params", "measures", "kpis", "org", "templates"] {
        assert!(m.get(k).is_some(), "IR thiếu khóa {:?}", k);
    }
    assert!(ir.params.iter().any(|p| p.name == "orgShare" && (p.value.as_f64().unwrap_or(0.0) - 0.5).abs() < 1e-12), "IR không mang giá trị tham số truyền vào");
    assert!(kpil::goenc::to_yaml(&ir).starts_with("kpil_ir: \"3\"\n"));
    // gói chuẩn đã import nằm trong khóa std
    let src = "package s\nimport \"kpil/nd335\"\ntemplate T for title == \"CV\" {\n grading = nd335.XepLoai\n part p 100% { use nd335.ChatLuong }\n}\n";
    let (sp, d) = kpil::compile_source("s.kpil", src, &Options::default());
    assert_eq!(d.count(Severity::Error), 0, "{:?}", d.list);
    assert!(kpil::build_ir(&sp).std.contains_key("nd335"), "IR thiếu gói chuẩn nd335");
}
