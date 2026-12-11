//! Nhúng thư viện chuẩn KPIL (std/*.kpil) vào crate lúc build.
//!
//! Nguồn chuẩn duy nhất là thư mục `std/` ở gốc repo (cạnh `spec/`), dùng chung với bản Go.
//! Khi crate được đóng gói riêng (crates.io) thì `../std` không còn; lúc đó đọc `std/` trong
//! thư mục crate (bản sao tạo lúc đóng gói, không nằm trong git).
use std::{env, fs, path::PathBuf};

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let candidates = [manifest.join("..").join("std"), manifest.join("std")];
    let dir = candidates
        .iter()
        .find(|d| d.join("nd335.kpil").is_file())
        .unwrap_or_else(|| panic!("không tìm thấy thư viện chuẩn KPIL (../std/*.kpil)"))
        .clone();
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".kpil"))
        .collect();
    names.sort(); // như os.ReadDir của Go: theo tên tệp
    let mut out = String::from("// sinh bởi build.rs\npub(crate) static STD_SOURCES: &[(&str, &str)] = &[\n");
    for n in &names {
        let path = dir.join(n);
        println!("cargo:rerun-if-changed={}", path.display());
        out += &format!(
            "    ({:?}, include_str!({:?})),\n",
            n.trim_end_matches(".kpil"),
            path.to_string_lossy()
        );
    }
    out += "];\n";
    let od = PathBuf::from(env::var("OUT_DIR").unwrap());
    fs::write(od.join("std_sources.rs"), out).unwrap();
}
