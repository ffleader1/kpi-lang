//! Test so chéo Go ↔ Rust: chạy các ví dụ qua cả hai bản `kpil` và so kết quả.
//!
//! - `check --json`, `score --json`, `ir --json`: JSON phải bằng nhau (cùng khóa, cùng cấu trúc,
//!   số lệch < 1e-6). Danh sách chẩn đoán so như một tập (bản Go duyệt map nên thứ tự các chẩn
//!   đoán cùng vị trí có thể đổi giữa các lần chạy).
//! - `ir` (YAML) và mã thoát: phải giống hệt.
//!
//! Cần Go: bản Go được build từ `go/` bằng `go build ./cmd/kpil` (hoặc lấy từ biến môi trường
//! KPIL_GO). Test này được đánh dấu `#[ignore]` để `cargo test` thường
//! không cần Go; chạy bằng `cargo test --test cross -- --ignored` (test.bat / test.sh làm việc này).

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap()
}

fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{}.exe", name)
    } else {
        name.to_string()
    }
}

/// Đường dẫn tới binary bản Go.
fn go_binary() -> PathBuf {
    if let Ok(p) = std::env::var("KPIL_GO") {
        return PathBuf::from(p);
    }
    let root = repo_root();
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join(exe("kpil-go"));
    match Command::new("go").args(["build", "-o"]).arg(&out).arg("./cmd/kpil").current_dir(root.join("go")).output() {
        Ok(o) if o.status.success() => out,
        Ok(o) => panic!("go build ./cmd/kpil lỗi:\n{}", String::from_utf8_lossy(&o.stderr)),
        Err(e) => panic!("không chạy được `go` ({e}); cài Go hoặc đặt KPIL_GO=<đường dẫn binary kpil bản Go>"),
    }
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(bin: &Path, args: &[&str]) -> Out {
    let o = Command::new(bin).args(args).current_dir(repo_root()).output().unwrap_or_else(|e| panic!("chạy {}: {}", bin.display(), e));
    Out {
        code: o.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n"),
        stderr: String::from_utf8_lossy(&o.stderr).replace("\r\n", "\n"),
    }
}

/// So hai giá trị JSON: số lệch < 1e-6; mảng chẩn đoán (phần tử có "code") so như tập.
fn json_diff(path: &str, a: &Value, b: &Value, out: &mut Vec<String>) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            if (x - y).abs() >= 1e-6 {
                out.push(format!("{}: Go {} ≠ Rust {}", path, x, y));
            }
        }
        (Value::Object(x), Value::Object(y)) => {
            let kx: Vec<&String> = x.keys().collect();
            let ky: Vec<&String> = y.keys().collect();
            if kx != ky {
                out.push(format!("{}: khóa Go {:?} ≠ Rust {:?}", path, kx, ky));
                return;
            }
            for (k, v) in x {
                json_diff(&format!("{}.{}", path, k), v, &y[k], out);
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            if x.len() != y.len() {
                out.push(format!("{}: Go có {} phần tử, Rust có {}", path, x.len(), y.len()));
                return;
            }
            let is_diags = x.iter().all(|e| e.get("code").is_some());
            if is_diags {
                let key = |e: &Value| serde_json::to_string(e).unwrap();
                let mut sx: Vec<String> = x.iter().map(key).collect();
                let mut sy: Vec<String> = y.iter().map(key).collect();
                sx.sort();
                sy.sort();
                if sx != sy {
                    out.push(format!("{}: danh sách chẩn đoán khác\n    Go:   {:?}\n    Rust: {:?}", path, sx, sy));
                }
                return;
            }
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                json_diff(&format!("{}[{}]", path, i), p, q, out);
            }
        }
        _ => {
            if a != b {
                out.push(format!("{}: Go {} ≠ Rust {}", path, a, b));
            }
        }
    }
}

/// Các tệp có đuôi `ext` trong thư mục `dir` (tương đối với gốc repo), đường dẫn tương đối, đã sắp xếp.
fn files_with_ext(dir: &str, ext: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(repo_root().join(dir))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(ext))
        .map(|n| format!("{}/{}", dir, n))
        .collect();
    v.sort();
    v
}

fn kpil_files(dir: &str) -> Vec<String> {
    files_with_ext(dir, ".kpil")
}

/// Các gói ví dụ trong examples/ (trừ ví dụ cố ý sai), dạng "examples/<tên>".
fn example_dirs() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(repo_root().join("examples"))
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n != "errors" && n != "sai")
        .map(|n| format!("examples/{}", n))
        .collect();
    v.sort();
    assert!(!v.is_empty(), "không thấy gói ví dụ nào trong examples/");
    v
}

#[test]
#[ignore = "cần Go; chạy bằng: cargo test --test cross -- --ignored"]
fn cross_go_rust() {
    let go = go_binary();
    let rs = PathBuf::from(env!("CARGO_BIN_EXE_kpil"));
    let with = |cmd: &str, files: &[String], extra: &[&str]| -> Vec<String> {
        let mut v = vec![cmd.to_string()];
        v.extend(files.iter().cloned());
        v.extend(extra.iter().map(|s| s.to_string()));
        v
    };
    let mut json_cases: Vec<Vec<String>> = Vec::new();
    let mut exact_cases: Vec<Vec<String>> = Vec::new();
    // Mọi gói ví dụ có trong examples/ (trừ ví dụ cố ý sai): check, ir, score với từng tệp số liệu.
    for dir in example_dirs() {
        let files = kpil_files(&dir);
        json_cases.push(with("check", &files, &["--json"]));
        json_cases.push(with("ir", &files, &["--json"]));
        exact_cases.push(with("ir", &files, &[]));
        for data in files_with_ext(&dir, ".yaml") {
            json_cases.push(with("score", &files, &["--json", "--data", &data]));
        }
    }
    // Các ca tuân thủ có số liệu (v3: doc, watch, tham số có/không, agg, proof, terms, threshold…):
    // so cả ir và score, không chỉ điểm.
    let mut conf: Vec<String> = std::fs::read_dir(repo_root().join("tests/conformance"))
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().join("data.yaml").exists())
        .map(|e| format!("tests/conformance/{}", e.file_name().to_string_lossy()))
        .collect();
    conf.sort();
    for dir in &conf {
        let files = kpil_files(dir);
        let data = format!("{}/data.yaml", dir);
        json_cases.push(with("ir", &files, &["--json"]));
        json_cases.push(with("score", &files, &["--json", "--data", &data]));
        if dir.contains("-v6-at-") {
            for day in ["2026-01-15", "2026-03-31", "2026-06-30"] {
                json_cases.push(with("score", &files, &["--json", "--data", &data, "--at", day]));
            }
        }
    }
    // Tham số truyền từ ngoài (ví dụ acme), kể cả ngoài khoảng cho phép.
    let acme = kpil_files("examples/acme");
    let acme_data = ["--data", "examples/acme/data_2026.yaml"];
    let p50 = ["--param", "orgShare=50%", "--param", "penaltyPerDefect=40%"];
    json_cases.push(with("check", &acme, &["--json", "--param", "orgShare=120%"]));
    json_cases.push(with("ir", &acme, &[&["--json"][..], &p50[..]].concat()));
    json_cases.push(with("score", &acme, &[&["--json"][..], &acme_data[..], &p50[..]].concat()));
    // Tua số liệu (§19): trong kỳ, ngoài kỳ, ngày viết sai.
    for day in ["2026-03-31", "2026-06-30"] {
        json_cases.push(with("score", &acme, &[&["--json", "--at", day][..], &acme_data[..]].concat()));
    }
    for day in ["2031-01-01", "30/6/2026"] {
        exact_cases.push(with("score", &acme, &[&["--at", day][..], &acme_data[..]].concat()));
    }
    // Ví dụ cố ý sai.
    // explain: tổ chức, một người, KPI gói chuẩn không có, người không có (mã thoát + thông báo)
    json_cases.push(with("explain", &acme, &[&["--json", "--kpi", "CriticalOnTime"][..], &acme_data[..]].concat()));
    json_cases.push(with("explain", &acme, &[&["--json", "--kpi", "Output", "--person", "plt-3"][..], &acme_data[..]].concat()));
    exact_cases.push(with("explain", &acme, &[&["--kpi", "Quality", "--person", "plt-4"][..], &acme_data[..]].concat()));
    exact_cases.push(with("explain", &acme, &[&["--kpi", "Khong"][..], &acme_data[..]].concat()));
    exact_cases.push(with("explain", &acme, &[&["--kpi", "Output", "--person", "khong"][..], &acme_data[..]].concat()));
    let errs = vec!["examples/errors/errors.kpil".to_string()];
    let syn = vec!["examples/errors/syntax_errors.kpil".to_string()];
    json_cases.push(with("check", &errs, &["--json"]));
    json_cases.push(with("check", &syn, &["--json"]));
    exact_cases.push(with("ir", &errs, &["--json"]));
    exact_cases.push(with("score", &errs, &[&["--json"][..], &acme_data[..]].concat()));
    let mut problems = Vec::new();
    for args in &json_cases {
        let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let (g, r) = (run(&go, &a), run(&rs, &a));
        let label = a.join(" ");
        if g.code != r.code {
            problems.push(format!("{}: mã thoát Go {} ≠ Rust {}", label, g.code, r.code));
        }
        let gv: Value = serde_json::from_str(&g.stdout).unwrap_or_else(|e| panic!("{}: JSON của Go hỏng: {}\n{}", label, e, g.stderr));
        let rv: Value = serde_json::from_str(&r.stdout).unwrap_or_else(|e| panic!("{}: JSON của Rust hỏng: {}\n{}", label, e, r.stderr));
        let mut d = Vec::new();
        json_diff("$", &gv, &rv, &mut d);
        for x in d {
            problems.push(format!("{}: {}", label, x));
        }
    }
    for args in &exact_cases {
        let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let (g, r) = (run(&go, &a), run(&rs, &a));
        let label = a.join(" ");
        if (g.code, &g.stdout, &g.stderr) != (r.code, &r.stdout, &r.stderr) {
            problems.push(format!("{}: đầu ra khác (mã thoát Go {}, Rust {})", label, g.code, r.code));
        }
    }
    eprintln!("so chéo: {} lệnh JSON + {} lệnh so từng byte, khác {}", json_cases.len(), exact_cases.len(), problems.len());
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}
