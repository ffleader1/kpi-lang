//! Example: check and score the Acme KPI set.
//! Run: cargo run --example score   (inside rust/)

use kpil::{build_ir, compile_files, goenc, load_data_file, score, Options, Severity};

fn main() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../examples/acme");
    let mut files: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path().display().to_string())
        .filter(|p| p.ends_with(".kpil"))
        .collect();
    files.sort();

    // Override a parameter without editing files (same as --param).
    let opt = Options::with_params([("orgShare", "50%")]);
    let (pkg, diags) = compile_files(&files, &opt);
    for d in &diags.list {
        println!("{}:{}:{}: {} {}", d.pos.file, d.pos.line, d.pos.col, d.code, d.message);
    }
    if diags.count(Severity::Error) > 0 {
        std::process::exit(1);
    }

    let data = load_data_file(&format!("{dir}/data_2026.yaml")).expect("bad data file");
    let (report, issues) = score(&pkg, &data);
    println!("{} data issues", issues.list.len());
    if let Some(org) = &report.org {
        println!("{}: score {:.4}, rating {}", org.name, org.score.unwrap_or(f64::NAN), org.grade);
    }
    for p in &report.people {
        println!("  {} — {:.4} {}", p.name, p.score.unwrap_or(f64::NAN), p.grade);
    }

    // Byte-identical to `kpil ir --json` from the Go implementation.
    let ir = build_ir(&pkg);
    println!("IR: {} bytes of JSON", goenc::to_json(&ir).len());
}
