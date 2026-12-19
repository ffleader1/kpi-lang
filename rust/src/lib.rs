//! KPIL — ngôn ngữ đặc tả và chấm điểm KPI. Bản cài đặt Rust, cho kết quả giống hệt bản Go
//! tham chiếu (thư mục gốc repo). Đặc tả: `spec/SPEC.md`.

mod check;
pub mod data;
pub mod diag;
mod eval;
pub mod explain;
pub mod goenc;
pub mod gofmt;
pub mod ir;
pub mod program;
pub mod report;
mod rewind;
pub mod scoring;
pub mod syntax;
mod types;
mod unicode_tables;
pub mod units;
pub mod v4;
pub mod words;
pub mod yaml;

pub use data::{load_data, load_data_file, Data, DataError, Date};
pub use diag::{rules, Diagnostic, Diagnostics, Ref, Rule, Severity};
pub use program::{
    compile, compile_files, compile_source, compile_sources, std_packages, std_source, Options, Package,
};
pub use ir::{build_ir, Ir};
pub use explain::{explain, Explanation, TaskSet};
pub use report::{score, Report};
