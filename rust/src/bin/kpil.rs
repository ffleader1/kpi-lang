//! Lệnh `kpil` bản Rust — cùng lệnh, cùng cờ, cùng mã thoát với bản Go (`cmd/kpil`).
//!
//! ```text
//! kpil check <tệp.kpil>…                     kiểm tra bộ KPI
//! kpil score <tệp.kpil>… --data <số-liệu.yaml> [--person id|all]
//! kpil explain <tệp.kpil>… --data <số-liệu.yaml> --kpi <tên> [--person id]
//!                                            các việc mà công thức KPI tính (org nếu không có --person)
//!                                            (score, explain: --at yyyy-mm-dd tua số liệu về ngày đó, §19)
//! kpil ir    <tệp.kpil>… [--json]             xuất dạng trung gian (YAML mặc định)
//! kpil std   [tên]                            xem mã nguồn thư viện chuẩn
//! kpil rules                                  danh sách luật kiểm tra
//! ```
//! Cờ chung: --param ten=giá-trị (lặp lại được), --full, --json.

use kpil::goenc::{to_json, to_yaml};
use kpil::{build_ir, compile_files, explain, load_data_file, rules, score, std_packages, std_source, Date, Options, Package, Severity};
use std::collections::BTreeMap;
use std::io::Write;

struct Flags {
    files: Vec<String>,
    params: BTreeMap<String, String>,
    data: String,
    person: String,
    kpi: String,
    at: String,
    json: bool,
    full: bool,
}

/// Thoát chương trình sau khi đẩy hết dữ liệu ra.
fn exit(code: i32) -> ! {
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    std::process::exit(code)
}

fn usage() -> ! {
    eprint!(
        "kpil — ngôn ngữ đặc tả và chấm điểm KPI

  kpil check <tệp.kpil>…  [--param ten=giá-trị]… [--full] [--json]
  kpil score <tệp.kpil>…  --data <số-liệu.yaml> [--at yyyy-mm-dd] [--person <id>|all] [--param …]… [--json]
  kpil explain <tệp.kpil>… --data <số-liệu.yaml> --kpi <tên> [--at yyyy-mm-dd] [--person <id>] [--param …]… [--json]
  kpil ir    <tệp.kpil>…  [--param …]… [--json]
  kpil std   [tên-gói]
  kpil rules
"
    );
    exit(2)
}

fn parse_flags(args: &[String]) -> Flags {
    let mut f = Flags { files: Vec::new(), params: BTreeMap::new(), data: String::new(), person: String::new(), kpi: String::new(), at: String::new(), json: false, full: false };
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        let mut next = || -> String {
            if i + 1 >= args.len() {
                eprintln!("thiếu giá trị sau {}", a);
                exit(2);
            }
            i += 1;
            args[i].clone()
        };
        match a.as_str() {
            "--param" | "-p" => {
                let kv = next();
                let Some((k, v)) = kv.split_once('=') else {
                    eprintln!("--param cần dạng ten=giá-trị, vd --param orgShare=50%");
                    exit(2);
                };
                f.params.insert(k.trim().to_string(), v.trim().to_string());
            }
            "--data" => f.data = next(),
            "--person" => f.person = next(),
            "--at" => f.at = next(),
            "--kpi" => f.kpi = next(),
            "--json" => f.json = true,
            "--full" => f.full = true,
            _ if a.starts_with('-') => {
                eprintln!("cờ lạ {}", a);
                usage();
            }
            _ => f.files.push(a.clone()),
        }
        i += 1;
    }
    f
}

fn org_text(p: &Package) -> String {
    match &p.org {
        Some(o) => format!(" · org {}", o.name),
        None => String::new(),
    }
}

fn run() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        usage();
    }
    let cmd = args[1].as_str();
    let mut f = parse_flags(&args[2..]);
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    match cmd {
        "rules" => {
            let _ = writeln!(out, "{:<6} {:<9} {:<22} {}", "Mã", "Mặc định", "Khóa policy", "Luật");
            for r in rules() {
                let p = if r.policy.is_empty() { "(cứng)" } else { r.policy };
                let _ = writeln!(out, "{:<6} {:<9} {:<22} {}", r.code, r.default.key(), p, r.title);
            }
            return;
        }
        "std" => {
            if f.files.is_empty() {
                for n in std_packages() {
                    let _ = writeln!(out, "kpil/{}", n);
                }
                return;
            }
            let name = f.files[0].strip_prefix("kpil/").unwrap_or(&f.files[0]);
            match std_source(name) {
                Some(src) => {
                    let _ = out.write_all(src.as_bytes());
                }
                None => {
                    eprintln!("không có gói chuẩn {}", f.files[0]);
                    exit(1);
                }
            }
            return;
        }
        "check" | "score" | "ir" | "explain" => {}
        _ => usage(),
    }
    if f.files.is_empty() {
        usage();
    }
    let mut data = None;
    let mut cut = Vec::new();
    if cmd == "explain" && f.kpi.is_empty() {
        eprintln!("explain cần --kpi <tên KPI>");
        exit(2);
    }
    if cmd == "score" || cmd == "explain" {
        if f.data.is_empty() {
            eprintln!("{} cần --data <tệp số liệu .yaml>", cmd);
            exit(2);
        }
        match load_data_file(&f.data) {
            Ok(mut d) => {
                if !f.at.is_empty() {
                    let Some(day) = Date::parse(&f.at) else {
                        eprintln!("--at cần ngày dạng yyyy-mm-dd, không phải '{}'", f.at);
                        exit(2);
                    };
                    match d.at(day) {
                        Ok((x, c)) => (d, cut) = (x, c),
                        Err(e) => {
                            eprintln!("✗ {}", e);
                            exit(1);
                        }
                    }
                }
                // tham số trong tệp số liệu; --param trên dòng lệnh được ưu tiên hơn
                for (k, v) in &d.params {
                    f.params.entry(k.clone()).or_insert_with(|| v.clone());
                }
                data = Some(d);
            }
            Err(e) => {
                eprintln!("✗ {}", e);
                exit(1);
            }
        }
    }
    let (pkg, mut d) = compile_files(&f.files, &Options { params: f.params.clone(), ..Default::default() });
    d.sort();
    let n_err = d.count(Severity::Error);
    if cmd == "check" {
        if f.json {
            let _ = writeln!(out, "{}", if d.list.is_empty() { "null".to_string() } else { to_json(&d.list) });
        } else {
            let _ = writeln!(
                out,
                "Gói {}: {} tham số · {} measure · {} kpi · {} template{}",
                pkg.name,
                pkg.params.len(),
                pkg.measures.len(),
                pkg.kpis.len(),
                pkg.templates.len(),
                org_text(&pkg)
            );
            let _ = writeln!(
                out,
                "Kết quả: {} LỖI · {} CẢNH BÁO · {} GHI CHÚ",
                n_err,
                d.count(Severity::Warning),
                d.count(Severity::Info)
            );
            let _ = d.print(&mut out, f.full);
            if n_err > 0 {
                let _ = writeln!(out, "\n✗ KHÔNG HỢP LỆ ({} lỗi)", n_err);
            } else {
                let _ = writeln!(out, "\n✓ HỢP LỆ");
            }
        }
        drop(out);
        if n_err > 0 {
            exit(1);
        }
        return;
    }
    if n_err > 0 {
        drop(out);
        eprintln!("✗ Bộ KPI còn {} lỗi — dừng (chạy 'kpil check' để xem chi tiết)", n_err);
        let _ = d.print(&mut std::io::stderr(), false);
        exit(1);
    }
    if cmd == "ir" {
        let ir = build_ir(&pkg);
        if f.json {
            let _ = writeln!(out, "{}", to_json(&ir));
        } else {
            let _ = out.write_all(to_yaml(&ir).as_bytes());
        }
        return;
    }
    let data = data.unwrap();
    if cmd == "explain" {
        let subj = if f.person.is_empty() { "org" } else { f.person.as_str() };
        match explain(&pkg, &data, &f.kpi, subj) {
            Ok(ex) => {
                if f.json {
                    let _ = writeln!(out, "{}", to_json(&ex));
                } else {
                    let _ = out.write_all(ex.text().as_bytes());
                }
            }
            Err(e) => {
                drop(out);
                eprintln!("✗ {}", e);
                exit(1);
            }
        }
        return;
    }
    let (rep, mut dd) = score(&pkg, &data);
    dd.list.splice(0..0, cut);
    dd.sort();
    if f.json {
        // như map[string]any của Go: khóa xếp theo bảng chữ cái
        let issues = if dd.list.is_empty() { serde_json::Value::Null } else { serde_json::to_value(&dd.list).unwrap() };
        let mut m = serde_json::Map::new();
        m.insert("issues".into(), issues);
        m.insert("report".into(), serde_json::to_value(&rep).unwrap());
        let _ = writeln!(out, "{}", to_json(&serde_json::Value::Object(m)));
    } else {
        let _ = out.write_all(rep.text(&f.person).as_bytes());
        if !dd.list.is_empty() {
            let _ = writeln!(
                out,
                "\nVẤN ĐỀ SỐ LIỆU: {} LỖI · {} CẢNH BÁO · {} GHI CHÚ",
                dd.count(Severity::Error),
                dd.count(Severity::Warning),
                dd.count(Severity::Info)
            );
            let _ = dd.print(&mut out, f.full);
        }
    }
    drop(out);
    if dd.count(Severity::Error) > 0 {
        exit(1);
    }
}

fn main() {
    // Ngăn xếp lớn: biểu thức rất dài được kiểm tra/tính bằng đệ quy (Go tự nới ngăn xếp, Rust thì không).
    let child = std::thread::Builder::new().stack_size(256 << 20).spawn(run).expect("không tạo được luồng");
    if child.join().is_err() {
        exit(3);
    }
    exit(0);
}
