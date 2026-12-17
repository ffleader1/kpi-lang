//! Nhúng các gói KPIL (packages/<ten>/<ten>.kpil) vào crate lúc build, để import kiểu cũ
//! "kpil/<ten>" còn chạy.
//!
//! Nguồn duy nhất là thư mục `packages/` ở gốc repo (cạnh `spec/`), dùng chung với bản Go.
//! Khi crate được đóng gói riêng (crates.io) thì `../packages` không còn; lúc đó đọc `packages/`
//! trong thư mục crate (bản sao tạo lúc đóng gói, không nằm trong git).
use std::{env, fs, path::PathBuf};

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let candidates = [manifest.join("..").join("packages"), manifest.join("packages")];
    let dir = candidates
        .iter()
        .find(|d| d.is_dir())
        .unwrap_or_else(|| panic!("không tìm thấy thư mục gói KPIL (../packages)"))
        .clone();
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| dir.join(n).join(format!("{}.kpil", n)).is_file())
        .collect();
    names.sort(); // như os.ReadDir của Go: theo tên
    let mut out = String::from("// sinh bởi build.rs\npub(crate) static STD_SOURCES: &[(&str, &str)] = &[\n");
    for n in &names {
        let path = dir.join(n).join(format!("{}.kpil", n));
        println!("cargo:rerun-if-changed={}", path.display());
        out += &format!("    ({:?}, include_str!({:?})),\n", n, path.to_string_lossy());
    }
    out += "];\n";
    let od = PathBuf::from(env::var("OUT_DIR").unwrap());
    fs::write(od.join("std_sources.rs"), out).unwrap();
}
