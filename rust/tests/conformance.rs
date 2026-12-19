//! Bộ kiểm thử tuân thủ: đọc trực tiếp `../tests/conformance/NNN-ten/` (dùng chung với bản Go).
//! Định dạng mô tả trong `tests/conformance/README.md`; quy tắc so khớp giống `conformance_test.go`.
//!
use kpil::report::EvalResult;
use kpil::v4::Host;
use kpil::{compile_files, load_data_file, score, Date, Diagnostic, Options, Package, Severity};
use kpil::yaml::{parse_document, Decoder};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Default, Debug)]
struct Expect {
    desc: String,
    params: BTreeMap<String, String>,
    diags: Vec<String>,
    data_diags: Vec<String>,
    data_refs: Vec<String>,
    scores: BTreeMap<String, Option<f64>>,
    grades: BTreeMap<String, String>,
    items: BTreeMap<String, BTreeMap<String, f64>>,
    parts: BTreeMap<String, Option<f64>>,
    /// v6: tua số liệu tới ngày này rồi chấm (§19)
    at: String,
    /// v4: Options.host
    host: Option<Host>,
    /// v4: tên → đoạn phải có trong what + " " + note
    what_has: BTreeMap<String, String>,
}

fn load_expect(path: &Path) -> Expect {
    let src = std::fs::read_to_string(path).unwrap();
    let node = parse_document(&src).unwrap().expect("expect.yaml rỗng");
    let mut d = Decoder::default();
    let mut e = Expect::default();
    for (k, v, line) in d.map(&node, "conformance.expectFile") {
        match k {
            "desc" => e.desc = d.string(v),
            "at" => e.at = d.string(v),
            "params" => {
                for (pk, pv, _) in d.map(v, "map[string]string") {
                    let s = d.string(pv);
                    e.params.insert(pk.to_string(), s);
                }
            }
            "diags" => e.diags = d.seq(v, "[]string").into_iter().map(|n| n.scalar().unwrap_or("").to_string()).collect(),
            "data_diags" => e.data_diags = d.seq(v, "[]string").into_iter().map(|n| n.scalar().unwrap_or("").to_string()).collect(),
            "data_refs" => e.data_refs = d.seq(v, "[]string").into_iter().map(|n| n.scalar().unwrap_or("").to_string()).collect(),
            "scores" => {
                for (sk, sv, _) in d.map(v, "map[string]*float64") {
                    let f = d.float(sv);
                    e.scores.insert(sk.to_string(), f);
                }
            }
            "grades" => {
                for (gk, gv, _) in d.map(v, "map[string]string") {
                    let s = d.string(gv);
                    e.grades.insert(gk.to_string(), s);
                }
            }
            "parts" => {
                for (pk, pv, _) in d.map(v, "map[string]*float64") {
                    let f = d.float(pv);
                    e.parts.insert(pk.to_string(), f);
                }
            }
            "items" => {
                for (ik, iv, _) in d.map(v, "map[string]map[string]float64") {
                    let mut m = BTreeMap::new();
                    for (fk, fv, _) in d.map(iv, "map[string]float64") {
                        if let Some(f) = d.float(fv) {
                            m.insert(fk.to_string(), f);
                        }
                    }
                    e.items.insert(ik.to_string(), m);
                }
            }
            "host" => {
                let mut h = Host::default();
                let strs = |d: &mut Decoder, n| d.seq(n, "[]string").into_iter().map(|x| x.scalar().unwrap_or("").to_string()).collect::<Vec<_>>();
                for (hk, hv, hl) in d.map(v, "kpil.Host") {
                    match hk {
                        "task_fields" => h.task_fields = strs(&mut d, hv),
                        "feeds" => h.feeds = strs(&mut d, hv),
                        "person_attrs" => h.person_attrs = strs(&mut d, hv),
                        "periods" => h.periods = d.bool(hv).unwrap_or(false),
                        _ => d.unknown_field(hl, hk, "kpil.Host"),
                    }
                }
                e.host = Some(h);
            }
            "what_has" => {
                for (wk, wv, _) in d.map(v, "map[string]string") {
                    let s = d.string(wv);
                    e.what_has.insert(wk.to_string(), s);
                }
            }
            _ => d.unknown_field(line, k, "kpil.expectFile"),
        }
    }
    d.finish().unwrap_or_else(|err| panic!("{}: {}", path.display(), err));
    e
}

struct Spec {
    sev: String,
    code: String,
    line: usize,
    col: usize,
    raw: String,
}

fn parse_spec(s: &str) -> Result<Spec, String> {
    let f: Vec<&str> = s.split_whitespace().collect();
    if f.len() != 2 {
        return Err(format!("chẩn đoán mong đợi {:?} phải có dạng \"error REF01@3:5\"", s));
    }
    let (code, pos) = f[1].split_once('@').unwrap_or((f[1], ""));
    let mut sp = Spec { sev: f[0].into(), code: code.into(), line: 0, col: 0, raw: s.into() };
    if !pos.is_empty() {
        let (l, c) = pos.split_once(':').unwrap_or((pos, ""));
        sp.line = l.parse().map_err(|e| format!("{}", e))?;
        if !c.is_empty() {
            sp.col = c.parse().map_err(|e| format!("{}", e))?;
        }
    }
    Ok(sp)
}

/// Một chẩn đoán đã có, ở dạng đủ để so khớp.
struct Got {
    sev: String,
    code: String,
    line: usize,
    col: usize,
    text: String,
}

/// So khớp đúng tập (multiset) chẩn đoán; trả mô tả sai khác.
fn match_diags(want: &[String], got: &[Got]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut specs = Vec::new();
    for w in want {
        match parse_spec(w) {
            Ok(s) => specs.push(s),
            Err(e) => problems.push(e),
        }
    }
    // khớp các mong đợi cụ thể (có vị trí) trước
    specs.sort_by_key(|s| std::cmp::Reverse(s.col * 1000 + s.line));
    let mut used = vec![false; got.len()];
    for s in &specs {
        let found = got.iter().enumerate().position(|(i, d)| {
            !used[i] && d.sev == s.sev && d.code == s.code && (s.line == 0 || d.line == s.line) && (s.col == 0 || d.col == s.col)
        });
        match found {
            Some(i) => used[i] = true,
            None => problems.push(format!("thiếu: {}", s.raw)),
        }
    }
    for (i, d) in got.iter().enumerate() {
        if !used[i] {
            problems.push(format!("thừa: {} {}@{}:{} — {}", d.sev, d.code, d.line, d.col, d.text));
        }
    }
    problems
}

/// Mỗi dòng "MÃ kind[:name[:field]]" phải có một chẩn đoán cùng mã mà ref khớp (như matchRefs của Go).
fn match_refs(want: &[String], got: &[Diagnostic]) -> Vec<String> {
    let mut problems = Vec::new();
    for w in want {
        let Some((code, rest)) = w.split_once(' ') else {
            problems.push(format!("ref mong đợi {:?} phải có dạng \"DAT02 measure:ten:actual\"", w));
            continue;
        };
        let f: Vec<&str> = rest.splitn(3, ':').collect();
        let found = got.iter().any(|d| {
            d.code == code
                && d.r#ref.as_ref().is_some_and(|r| {
                    r.kind == f[0] && (f.len() < 2 || r.name == f[1]) && (f.len() < 3 || r.field == f[2])
                })
        });
        if !found {
            problems.push(format!("thiếu ref: {}", w));
        }
    }
    problems
}

fn got_of(d: &Diagnostic) -> Got {
    Got {
        sev: d.severity.key().to_string(),
        code: d.code.clone(),
        line: d.pos.line,
        col: d.pos.col,
        text: format!("{}: {}", d.subject, d.message),
    }
}

fn case_dirs() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("tests").join("conformance");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&root)
        .unwrap_or_else(|e| panic!("không đọc được {}: {}", root.display(), e))
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && p.file_name().unwrap().to_string_lossy().starts_with(|c: char| c.is_ascii_digit()))
        .collect();
    dirs.sort();
    dirs
}

fn kpil_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().map(|x| x == "kpil").unwrap_or(false))
        .collect();
    files.sort();
    files
}

#[test]
fn conformance() {
    let dirs = case_dirs();
    assert!(dirs.len() >= 100, "chỉ thấy {} ca kiểm thử tuân thủ", dirs.len());
    let mut failures = Vec::new();
    let mut ran = 0;
    for dir in &dirs {
        let name = dir.file_name().unwrap().to_string_lossy().to_string();
        let exp = load_expect(&dir.join("expect.yaml"));
        ran += 1;
        let mut problems = Vec::new();
        run_case(dir, &exp, &mut problems);
        if !problems.is_empty() {
            failures.push(format!("{} — {}\n  {}", name, exp.desc, problems.join("\n  ")));
        }
    }
    eprintln!("tuân thủ: chạy {} ca, trượt {}", ran, failures.len());
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// what + " " + note của khai báo tên `name` ("K" hoặc "nd335.ChatLuong").
fn meta_text(pkg: &Package, name: &str) -> String {
    let (p, n) = match name.split_once('.') {
        Some((a, r)) => match pkg.imports.get(a) {
            Some(p) => (p, r),
            None => return String::new(),
        },
        None => (pkg, name),
    };
    if let Some(k) = p.kpis.iter().find(|k| k.name == n) {
        return format!("{} {}", k.meta.what, k.note); // trường IR đọc
    }
    if let Some(m) = p.measures.iter().find(|m| m.name == n) {
        return format!("{} {}", m.meta.what, m.meta.note);
    }
    if let Some(x) = p.params.iter().find(|x| x.name == n) {
        return format!("{} {}", x.meta.what, x.meta.note);
    }
    String::new()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn fmtp(p: Option<f64>) -> String {
    match p {
        None => "không có".into(),
        Some(v) => format!("{}", v),
    }
}

fn run_case(dir: &Path, exp: &Expect, problems: &mut Vec<String>) {
    let files: Vec<String> = kpil_files(dir).iter().map(|p| p.display().to_string()).collect();
    let data_path = dir.join("data.yaml");
    let mut params = BTreeMap::new();
    let data = if data_path.exists() {
        match load_data_file(&data_path.display().to_string()) {
            Ok(d) => {
                params.extend(d.params.clone());
                Some(d)
            }
            Err(e) => {
                problems.push(format!("data.yaml: {}", e));
                return;
            }
        }
    } else {
        None
    };
    params.extend(exp.params.clone());
    let (pkg, d) = compile_files(&files, &Options { params, host: exp.host.clone() });
    let got: Vec<Got> = d.list.iter().map(got_of).collect();
    for p in match_diags(&exp.diags, &got) {
        problems.push(format!("chẩn đoán khi kiểm tra: {}", p));
    }
    for (name, want) in &exp.what_has {
        let got = meta_text(&pkg, name);
        if !got.contains(want.as_str()) {
            problems.push(format!("what/note của {} là {:?}, cần có {:?}", name, got, want));
        }
    }
    let Some(data) = data else { return };
    if d.count(Severity::Error) > 0 {
        problems.push("có số liệu nhưng chương trình còn lỗi".into());
        return;
    }
    let (data, cut) = if exp.at.is_empty() {
        (data, vec![])
    } else {
        match data.at(Date::parse(&exp.at).expect("at: yyyy-mm-dd")) {
            Ok(x) => x,
            Err(e) => {
                problems.push(format!("at: {}", e));
                return;
            }
        }
    };
    let (r, mut dd) = score(&pkg, &data);
    dd.list.splice(0..0, cut);
    let got: Vec<Got> = dd.list.iter().map(got_of).collect();
    for p in match_diags(&exp.data_diags, &got) {
        problems.push(format!("chẩn đoán khi chấm: {}", p));
    }
    for p in match_refs(&exp.data_refs, &dd.list) {
        problems.push(format!("ref của chẩn đoán khi chấm: {}", p));
    }
    let mut subjects: BTreeMap<String, &EvalResult> = BTreeMap::new();
    if let Some(o) = &r.org {
        subjects.insert("org".into(), o);
    }
    for p in &r.people {
        subjects.insert(p.subject.clone(), p);
    }
    for (sid, want) in &exp.scores {
        let got = subjects.get(sid).and_then(|r| r.score);
        let ok = match (want, got) {
            (None, None) => true,
            (Some(w), Some(g)) => near(*w, g),
            _ => false,
        };
        if !ok {
            problems.push(format!("điểm của {} = {}, muốn {}", sid, fmtp(got), fmtp(*want)));
        }
    }
    for (sid, want) in &exp.grades {
        let g = subjects.get(sid).map(|r| r.grade.clone());
        if g.as_deref() != Some(want.as_str()) {
            problems.push(format!("xếp loại của {} = {:?}, muốn {:?}", sid, g.unwrap_or_else(|| "(không có)".into()), want));
        }
    }
    for (key, want) in &exp.parts {
        let (sid, pname) = key.split_once('/').unwrap_or((key, ""));
        let mut found = None;
        if let Some(res) = subjects.get(sid) {
            for p in &res.parts {
                if p.name == pname {
                    found = Some(p.score);
                }
            }
        }
        match found {
            None => problems.push(format!("không có part {}", key)),
            Some(got) => {
                let ok = match (want, got) {
                    (None, None) => true,
                    (Some(w), Some(g)) => near(*w, g),
                    _ => false,
                };
                if !ok {
                    problems.push(format!("điểm part {} = {}, muốn {}", key, fmtp(got), fmtp(*want)));
                }
            }
        }
    }
    for (key, want) in &exp.items {
        let parts: Vec<&str> = key.splitn(3, '/').collect();
        if parts.len() != 3 {
            problems.push(format!("khóa items {:?} phải có dạng chủ-thể/part/kpi", key));
            continue;
        }
        let mut it = None;
        if let Some(res) = subjects.get(parts[0]) {
            for p in &res.parts {
                if p.name == parts[1] {
                    for x in &p.items {
                        if x.kpi == parts[2] {
                            it = Some(x);
                        }
                    }
                }
            }
        }
        let Some(it) = it else {
            problems.push(format!("không có KPI {} trong kết quả", key));
            continue;
        };
        for (field, w) in want {
            let got = match field.as_str() {
                "value" => it.value,
                "score" => it.score,
                "level" => Some(it.level as f64),
                _ => {
                    problems.push(format!("trường lạ {:?} trong items", field));
                    continue;
                }
            };
            if got.map(|g| !near(g, *w)).unwrap_or(true) {
                problems.push(format!("{}.{} = {}, muốn {} ({})", key, field, fmtp(got), w, it.note));
            }
        }
    }
}
