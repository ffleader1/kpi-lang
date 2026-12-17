//! Fuzz không cần crate ngoài: biến đổi ngẫu nhiên các tệp mẫu và chuỗi từ tố ngẫu nhiên.
//! Với mọi đầu vào: parser không panic, không treo; lỗi có mã và vị trí hợp lệ; nếu không lỗi
//! thì in ra rồi đọc lại phải ổn định (như `syntax/fuzz_test.go`).
//!
//! Số vòng mặc định đủ nhanh cho `cargo test`; chạy lâu hơn: `KPIL_FUZZ_ITERS=200000 cargo test --release --test fuzz`.

use kpil::syntax::{expr_string, format, parse, parse_expr};
use std::time::{Duration, Instant};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }
}

const FRAG: &[&str] = &[
    "(", ")", "[", "]", "{", "}", ",", ";", "\n", " ", "=", ":", ".", "..", "%", "&", "|", "&&", "||", "<", "<=", ">", ">=", "==",
    "!=", "!", "+", "-", "*", "/", "^", "\"", "“", "”", "×", "÷", "\\", "/*", "*/", "//", "kpi", "part", "use", "weight", "level",
    "limit", "of", "target", "unit", "param", "package", "import", "for", "in", "true", "org", "template", "scale", "grading",
    "measure", "policy", "5", "1e", "1_", "30%", "0.5", ".5", "5km", "x", "tỷLệ", "é", "\t", "@", "\u{0}", "\u{200b}", "1e400",
    "2^3", "VND/", "(VND/employee)", "\r",
];

fn corpus() -> Vec<Vec<u8>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut out = Vec::new();
    let mut dirs = vec![root.join("packages"), root.join("examples"), root.join("tests").join("conformance")];
    while let Some(d) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().map(|x| x == "kpil").unwrap_or(false) {
                out.push(std::fs::read(&p).unwrap());
            }
        }
    }
    out
}

fn mutate(r: &mut Rng, src: &[u8]) -> Vec<u8> {
    let mut s = src.to_vec();
    for _ in 0..1 + r.below(6) {
        let i = r.below(s.len() + 1);
        match r.below(10) {
            0..=3 => {
                let j = (i + 1 + r.below(8)).min(s.len());
                s.drain(i..j.max(i));
            }
            4..=7 => {
                let f = FRAG[r.below(FRAG.len())].as_bytes();
                s.splice(i..i, f.iter().copied());
            }
            8 => {
                let b = [0xffu8, 0xc0, 0x80, 0xed][r.below(4)];
                s.insert(i, b);
            }
            _ => {
                let j = (i + 1 + r.below(30)).min(s.len());
                let seg = s[i.min(j)..j].to_vec();
                let k = r.below(s.len() + 1);
                s.splice(k..k, seg);
            }
        }
    }
    s
}

fn check_file(src: &[u8]) {
    let t0 = Instant::now();
    let (file, errs) = parse("f.kpil", src);
    assert!(t0.elapsed() < Duration::from_secs(2), "parse quá chậm");
    let lines = src.iter().filter(|&&b| b == b'\n').count() + 1;
    for e in &errs {
        assert!(e.code == "SYN01" || e.code == "SYN02", "mã lạ {}", e.code);
        assert!(e.pos.line >= 1 && e.pos.line <= lines + 1 && e.pos.col >= 1, "vị trí sai {:?}", e.pos);
        assert!(!e.msg.is_empty());
    }
    if !errs.is_empty() {
        return;
    }
    let out = format(&file);
    let (f2, errs2) = parse("f.kpil", out.as_bytes());
    assert!(errs2.is_empty(), "in ra không đọc lại được: {:?}\n{}", errs2, out);
    assert_eq!(format(&f2), out, "Format không ổn định");
}

#[test]
fn fuzz_parse() {
    let iters: usize = std::env::var("KPIL_FUZZ_ITERS").ok().and_then(|s| s.parse().ok()).unwrap_or(3000);
    let corpus = corpus();
    assert!(!corpus.is_empty());
    let mut r = Rng(0x9E3779B97F4A7C15);
    for i in 0..iters {
        let src = if i % 4 == 3 {
            let mut s = b"package p\n".to_vec();
            for _ in 0..1 + r.below(30) {
                s.extend_from_slice(FRAG[r.below(FRAG.len())].as_bytes());
                if r.below(2) == 0 {
                    s.push(b' ');
                }
            }
            s
        } else {
            let base = &corpus[r.below(corpus.len())];
            mutate(&mut r, base)
        };
        check_file(&src);
    }
}

#[test]
fn fuzz_parse_expr() {
    let iters: usize = std::env::var("KPIL_FUZZ_ITERS").ok().and_then(|s| s.parse().ok()).unwrap_or(3000);
    let mut r = Rng(12345);
    let seeds = ["a + b * c", "-x", "f(a, b,)", "[1, 2]", "{a: 1}", "30%", "5 (km/hour)", "a < b && c", "x in [\"A\"]", "a.b.c(d)"];
    for i in 0..iters {
        let src = if i % 2 == 0 {
            let seed = seeds[r.below(seeds.len())];
            String::from_utf8_lossy(&mutate(&mut r, seed.as_bytes())).into_owned()
        } else {
            (0..1 + r.below(15)).map(|_| FRAG[r.below(FRAG.len())]).collect::<Vec<_>>().join(" ")
        };
        let (x, errs) = parse_expr("e", &src);
        if !errs.is_empty() {
            continue;
        }
        let s = expr_string(&x);
        let (y, errs) = parse_expr("e", &s);
        assert!(errs.is_empty(), "{:?} → {:?} không đọc lại được: {:?}", src, s, errs);
        assert_eq!(expr_string(&y), s);
    }
}

#[test]
fn long_operator_chains_do_not_overflow() {
    // chuỗi phép cộng dài: parser dựng cây bằng vòng lặp (không đệ quy theo độ dài)
    let src = format!("package p\nparam a = {}1\n", "1 + ".repeat(2000));
    let (_, errs) = parse("t", src.as_bytes());
    assert!(errs.is_empty());
}
