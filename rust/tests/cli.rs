//! Test lệnh `kpil` bản Rust — tương ứng `cmd/kpil/main_test.go` (cùng ca, cùng mã thoát).

use std::path::Path;
use std::process::Command;

fn run(args: &[&str]) -> (String, i32) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let o = Command::new(env!("CARGO_BIN_EXE_kpil")).args(args).current_dir(root).output().unwrap();
    let mut s = String::from_utf8_lossy(&o.stdout).into_owned();
    s.push_str(&String::from_utf8_lossy(&o.stderr));
    (s, o.status.code().unwrap_or(-1))
}

#[test]
fn cli() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files: Vec<String> = std::fs::read_dir(root.join("examples/acme"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".kpil"))
        .map(|n| format!("examples/acme/{}", n))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "không thấy examples/acme/*.kpil");
    let data = "examples/acme/data_2026.yaml";
    let f = |cmd: &str, extra: &[&str]| -> Vec<String> {
        let mut v = vec![cmd.to_string()];
        v.extend(files.iter().cloned());
        v.extend(extra.iter().map(|s| s.to_string()));
        v
    };
    let s = |v: &[&str]| -> Vec<String> { v.iter().map(|x| x.to_string()).collect() };
    let cases: Vec<(&str, Vec<String>, i32, Vec<&str>)> = vec![
        ("check ok", f("check", &[]), 0, vec!["✓ HỢP LỆ", "3 template"]),
        ("check sai", s(&["check", "examples/errors/errors.kpil"]), 1, vec!["WGT01", "✗ KHÔNG HỢP LỆ"]),
        ("check json", s(&["check", "examples/errors/errors.kpil", "--json"]), 1, vec!["\"code\""]),
        ("param", f("check", &["--param", "orgShare=120%"]), 1, vec!["PAR02"]),
        ("param sai cú pháp", f("check", &["--param", "abc"]), 2, vec!["ten=giá-trị"]),
        ("score", f("score", &["--data", data]), 0, vec!["TỔ CHỨC", "CÁ NHÂN"]),
        ("score một người", f("score", &["--data", data, "--person", "lead-plt"]), 0, vec!["Jordan Lee"]),
        ("score param", f("score", &["--data", data, "--param", "orgShare=50%"]), 0, vec!["50% (truyền vào)"]),
        ("score json", f("score", &["--data", data, "--json"]), 0, vec!["\"people\""]),
        ("score thiếu data", f("score", &[]), 2, vec![]),
        ("ir yaml", f("ir", &[]), 0, vec!["kpil_ir:"]),
        ("ir json", f("ir", &["--json"]), 0, vec!["\"kpil_ir\""]),
        ("std", s(&["std"]), 0, vec!["kpil/nd335"]),
        ("std nd335", s(&["std", "nd335"]), 0, vec!["package nd335"]),
        ("rules", s(&["rules"]), 0, vec!["WGT01", "weights_sum_100"]),
        ("lệnh lạ", s(&["xyz"]), 2, vec![]),
        ("tệp không có", s(&["check", "khong-co.kpil"]), 1, vec!["PKG01"]),
    ];
    for (name, args, code, has) in cases {
        let a: Vec<&str> = args.iter().map(|x| x.as_str()).collect();
        let (out, c) = run(&a);
        assert_eq!(c, code, "{}: mã thoát {}, muốn {}\n{}", name, c, code, out);
        for h in has {
            assert!(out.contains(h), "{}: đầu ra thiếu {:?}\n{}", name, h, out.lines().take(15).collect::<Vec<_>>().join("\n"));
        }
    }
    let a: Vec<String> = f("ir", &["--json"]);
    let a: Vec<&str> = a.iter().map(|x| x.as_str()).collect();
    let (out, _) = run(&a);
    let v: serde_json::Value = serde_json::from_str(&out).expect("ir --json không phải JSON hợp lệ");
    assert!(v.get("kpil_ir").is_some());
}
