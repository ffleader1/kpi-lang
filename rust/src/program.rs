//! Mô hình sau kiểm tra và các hàm biên dịch — tương ứng `program.go`.

use crate::check::Checker;
use crate::diag::{Diagnostics, Severity};
use crate::gofmt::quote;
use crate::syntax::{self, BlockDecl, Expr, Pos, Setting};
use crate::units::{Dim, Unit, UnitTable};
use std::collections::{BTreeMap, HashMap, HashSet};

mod std_sources {
    include!(concat!(env!("OUT_DIR"), "/std_sources.rs"));
}

/// Mã nguồn một gói nhúng sẵn (vd "nd335").
pub fn std_source(name: &str) -> Option<&'static str> {
    std_sources::STD_SOURCES.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

/// Các gói nhúng sẵn.
pub fn std_packages() -> Vec<&'static str> {
    std_sources::STD_SOURCES.iter().map(|(n, _)| *n).collect()
}

// ───────────────────────── mô hình sau kiểm tra ─────────────────────────

/// Khai báo cấp tệp mà một tên trỏ tới.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeclRef {
    Param(usize),
    Measure(usize),
    /// KPI cấp tệp (chỉ số trong `Package::kpis`)
    Kpi(usize),
    Scale(usize),
    Grading(usize),
    Org,
    Template(usize),
    Doc(usize),
    Subject(usize),
}

#[derive(Clone, Debug)]
pub(crate) struct Named {
    pub decl: DeclRef,
    pub pos: Pos,
}

impl DeclRef {
    pub(crate) fn kind_name(self) -> &'static str {
        match self {
            DeclRef::Param(_) => "param",
            DeclRef::Measure(_) => "measure",
            DeclRef::Kpi(_) => "kpi",
            DeclRef::Scale(_) => "scale",
            DeclRef::Grading(_) => "grading",
            DeclRef::Org | DeclRef::Template(_) => "org/template",
            DeclRef::Doc(_) => "doc",
            DeclRef::Subject(_) => "subject",
        }
    }
}

/// KPI cấp tệp hay KPI lồng trong part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KpiId {
    Top(usize),
    Local(usize),
}

/// Tham chiếu tới một KPI: `alias` = None nếu thuộc gói hiện tại, Some(bí danh import) nếu thuộc gói chuẩn.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KpiRef {
    pub alias: Option<String>,
    pub id: KpiId,
}

/// Tham chiếu tới một bảng xếp loại (gói hiện tại hoặc gói import).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GradingRef {
    pub alias: Option<String>,
    pub idx: usize,
}

/// Một gói KPIL đã kiểm tra (gói chính hoặc gói thư viện chuẩn).
#[derive(Clone, Debug, Default)]
pub struct Package {
    pub name: String,
    pub std: bool,
    pub units: UnitTable,
    pub params: Vec<Param>,
    pub measures: Vec<Measure>,
    /// KPI cấp tệp
    pub kpis: Vec<Kpi>,
    /// KPI lồng trong part (tham chiếu qua `KpiId::Local`)
    pub local_kpis: Vec<Kpi>,
    pub scales: Vec<Scale>,
    pub gradings: Vec<Grading>,
    pub org: Option<Eval>,
    pub templates: Vec<Eval>,
    pub policy: Policy,
    /// bí danh → gói
    pub imports: BTreeMap<String, Package>,
    /// văn bản căn cứ (doc)
    pub docs: Vec<Doc>,
    /// v5: loại đối tượng được chấm (subject)
    pub subjects: Vec<SubjectType>,
    /// v5: tên đọc của đơn vị tự khai (unit tyDong "tỷ đồng")
    pub(crate) unit_titles: BTreeMap<String, String>,
    pub(crate) names: HashMap<String, Named>,
    /// thứ nguyên của các phép tính trên tập việc, theo vị trí '(' (cho Term)
    pub(crate) term_dims: HashMap<Pos, Dim>,
    /// v4: trường việc và thuộc tính người gói dùng (cho HOST01, §17)
    pub(crate) used_fields: BTreeMap<String, Pos>,
    pub(crate) used_attrs: BTreeMap<String, Pos>,
}

/// Một văn bản căn cứ: `doc Ten "Tiêu đề" { number = "…", url = "…" }`.
#[derive(Clone, Debug, Default)]
pub struct Doc {
    pub name: String,
    pub title: String,
    pub number: String,
    pub url: String,
    pub note: String,
    pub pos: Pos,
    pub(crate) used: bool,
}

/// Một loại đối tượng được chấm (v5, §18.1): `subject truong "Trường" { what, note, kind, map }`.
/// Chỉ để chương trình nhúng trình bày (mỗi loại một nhóm / một tab); không ảnh hưởng điểm.
#[derive(Clone, Debug, Default)]
pub struct SubjectType {
    pub meta: Meta,
    pub name: String,
    pub title: String,
    /// people[].kind của loại này trong tệp số liệu, vd "co_so_gd"
    pub kind: String,
    /// tên bản đồ chương trình nhúng giữ (tuỳ chọn)
    pub map: String,
    pub pos: Pos,
    pub(crate) used: bool,
}

/// Một căn cứ: tên doc và vị trí trong văn bản (tùy chọn), vd `KH2027("PL2 mục XII.15")`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BasisRef {
    pub doc: String,
    pub at: String,
}

/// Phần mô tả cho người đọc (what, basis, note) của kpi, measure, part, param.
#[derive(Clone, Debug, Default)]
pub struct Meta {
    /// đã thay {tham số} bằng giá trị đang dùng (v4, §17.2)
    pub what: String,
    pub note: String,
    pub basis: Vec<BasisRef>,
    /// chữ như viết trong tệp (còn {tham số}) và vị trí, cho DOC02
    pub(crate) what_src: String,
    pub(crate) note_src: String,
    pub(crate) what_pos: Pos,
    pub(crate) note_pos: Pos,
}

impl Package {
    /// Tìm một khai báo cấp tệp theo tên.
    pub fn lookup(&self, name: &str) -> Option<DeclRef> {
        self.names.get(name).map(|n| n.decl)
    }

    /// Tham số cấp tệp theo tên.
    pub fn param(&self, name: &str) -> Option<&Param> {
        match self.lookup(name) {
            Some(DeclRef::Param(i)) => Some(&self.params[i]),
            _ => None,
        }
    }

    /// Gói chứa một tham chiếu (None = chính gói này).
    pub fn pkg(&self, alias: &Option<String>) -> &Package {
        match alias {
            None => self,
            Some(a) => &self.imports[a],
        }
    }

    pub(crate) fn kpi_in(&self, id: KpiId) -> &Kpi {
        match id {
            KpiId::Top(i) => &self.kpis[i],
            KpiId::Local(i) => &self.local_kpis[i],
        }
    }

    pub(crate) fn kpi_in_mut(&mut self, id: KpiId) -> &mut Kpi {
        match id {
            KpiId::Top(i) => &mut self.kpis[i],
            KpiId::Local(i) => &mut self.local_kpis[i],
        }
    }

    /// KPI mà một tham chiếu trỏ tới.
    pub fn kpi(&self, r: &KpiRef) -> &Kpi {
        self.pkg(&r.alias).kpi_in(r.id)
    }

    /// Bảng xếp loại mà một tham chiếu trỏ tới.
    pub fn grading(&self, r: &GradingRef) -> &Grading {
        &self.pkg(&r.alias).gradings[r.idx]
    }
}

#[derive(Clone, Debug, Default)]
pub struct Param {
    pub meta: Meta,
    pub name: String,
    pub title: String,
    /// tham số có/không (true | false)
    pub is_bool: bool,
    pub bool_value: bool,
    pub pkg: String,
    pub pos: Pos,
    /// đơn vị gốc
    pub value: f64,
    pub unit: Unit,
    pub lo: Option<f64>,
    pub hi: Option<f64>,
    pub overridden: bool,
    /// giá trị đang dùng, dạng nguồn
    pub raw: String,
    /// giá trị mặc định như viết trong tệp (cho DOC02)
    pub(crate) def_raw: String,
    pub(crate) used: bool,
    pub(crate) has_value: bool,
}

#[derive(Clone, Debug)]
pub struct Measure {
    pub meta: Meta,
    /// last | sum | mean | min | max (gộp các kỳ của số nhập tay)
    pub agg: String,
    pub name: String,
    pub title: String,
    pub pkg: String,
    pub pos: Pos,
    pub unit: Unit,
    /// None = nhập tay (from = input) hoặc feed
    pub from: Option<Expr>,
    pub input: bool,
    /// v4: from = feed("…"): số do chương trình nhúng gửi trong feeds
    pub feed: String,
    pub every: String,
    pub source: String,
    /// required | optional | none
    pub evidence: String,
    /// org | person
    pub scope: String,
    pub person_only: bool,
    pub(crate) decl: BlockDecl,
    pub(crate) at: HashMap<String, Pos>,
    pub(crate) used: bool,
    pub(crate) state: u8,
}

#[derive(Clone, Debug)]
pub struct Kpi {
    pub meta: Meta,
    pub source: String,
    pub name: String,
    pub title: String,
    pub pkg: String,
    pub pos: Pos,
    /// khai báo lồng trong part
    pub local: bool,
    pub formula: Option<Expr>,
    pub dim: Dim,
    pub dim_ok: bool,
    pub unit: Unit,
    /// up | down
    pub direction: String,
    /// levels | score | review
    pub mode: String,
    pub thresholds: Vec<f64>,
    pub thr_raw: Vec<String>,
    /// bản sao thang điểm (thang không đổi sau khi kiểm tra)
    pub scale: Option<Scale>,
    pub score_expr: Option<Expr>,
    pub target: Option<f64>,
    pub target_input: bool,
    pub review: Option<Review>,
    pub descr: Vec<String>,
    pub every: String,
    pub evidence: String,
    pub note: String,
    pub person_only: bool,
    pub scorable: bool,
    pub(crate) decl: BlockDecl,
    pub(crate) set: HashMap<String, Setting>,
    pub(crate) at: HashMap<String, Pos>,
    pub(crate) used: bool,
    pub(crate) state: u8,
}

impl Kpi {
    pub(crate) fn new(name: String, title: String, pos: Pos, pkg: &str, decl: BlockDecl, local: bool) -> Kpi {
        Kpi {
            meta: Meta::default(),
            source: String::new(),
            name,
            title,
            pkg: pkg.to_string(),
            pos,
            local,
            formula: None,
            dim: Dim::default(),
            dim_ok: false,
            unit: Unit::default(),
            direction: String::new(),
            mode: String::new(),
            thresholds: Vec::new(),
            thr_raw: Vec::new(),
            scale: None,
            score_expr: None,
            target: None,
            target_input: false,
            review: None,
            descr: Vec::new(),
            every: String::new(),
            evidence: String::new(),
            note: String::new(),
            person_only: false,
            scorable: false,
            decl,
            set: HashMap::new(),
            at: HashMap::new(),
            used: false,
            state: 0,
        }
    }
}

/// Các bên đánh giá và tỷ lệ.
#[derive(Clone, Debug)]
pub struct Review {
    pub roles: Vec<String>,
    pub weights: BTreeMap<String, f64>,
    pub pos: Pos,
}

#[derive(Clone, Debug)]
pub struct PartItem {
    pub kpi: KpiRef,
    /// points | pct | equal
    pub kind: String,
    /// điểm quan trọng hoặc tỷ lệ
    pub value: f64,
    /// tỷ lệ sau quy đổi (0..1)
    pub weight: f64,
    pub pos: Pos,
}

#[derive(Clone, Debug)]
pub struct Part {
    pub meta: Meta,
    pub name: String,
    pub title: String,
    pub pos: Pos,
    pub weight: f64,
    pub items: Vec<PartItem>,
    pub score: Option<Expr>,
    pub review: Option<Review>,
}

/// Một khối đánh giá: org hoặc template.
#[derive(Clone, Debug)]
pub struct Eval {
    /// org | template
    pub kind: String,
    pub name: String,
    pub title: String,
    pub pkg: String,
    pub pos: Pos,
    pub selector: Option<Expr>,
    pub grading: Option<GradingRef>,
    pub parts: Vec<Part>,
    /// "org" = xếp loại không cao hơn tổ chức
    pub capped_by: String,
    /// chỉ báo theo dõi, không tính điểm
    pub watch: Vec<KpiRef>,
    /// KPI lồng: tên → chỉ số trong `Package::local_kpis`
    pub locals: BTreeMap<String, usize>,
    /// v5: tên loại đối tượng (subject = ten); rỗng = không ghi
    pub subject: String,
}

#[derive(Clone, Debug)]
pub struct Scale {
    pub name: String,
    pub pos: Pos,
    pub levels: Vec<Level>,
    /// 0..1
    pub step: f64,
    /// chỉ số level "đạt mục tiêu" (0-based)
    pub target: i64,
}

#[derive(Clone, Debug)]
pub struct Level {
    pub name: String,
    pub lo: f64,
    pub hi: f64,
    pub target: bool,
    pub pos: Pos,
}

#[derive(Clone, Debug)]
pub struct Grade {
    pub name: String,
    /// -Inf nếu mở
    pub from: f64,
    /// +Inf nếu mở
    pub below: f64,
    pub pos: Pos,
}

#[derive(Clone, Debug)]
pub struct Limit {
    pub grade: String,
    pub of: String,
    pub ratio: f64,
    pub pos: Pos,
}

#[derive(Clone, Debug)]
pub struct Grading {
    pub name: String,
    pub pkg: String,
    pub pos: Pos,
    pub grades: Vec<Grade>,
    pub limits: Vec<Limit>,
}

impl Grading {
    /// Tra loại theo điểm (0..1).
    pub fn grade_of(&self, score: f64) -> String {
        for x in &self.grades {
            if score + 1e-9 >= x.from && (score < x.below - 1e-9 || x.below == f64::INFINITY) {
                return x.name.clone();
            }
        }
        "?".into()
    }

    /// Thứ hạng của loại (0 = thấp nhất), -1 nếu không có.
    pub fn rank(&self, name: &str) -> i64 {
        self.grades.iter().position(|x| x.name == name).map(|i| i as i64).unwrap_or(-1)
    }
}

/// Policy của gói.
#[derive(Clone, Debug)]
pub struct Policy {
    pub(crate) sev: HashMap<String, Severity>,
    /// normalize | bonus | as_is
    pub weights_mismatch: String,
    /// 0..1
    pub qualitative_max: f64,
    pub max_kpis: usize,
}

impl Default for Policy {
    fn default() -> Self {
        Policy { sev: HashMap::new(), weights_mismatch: String::new(), qualitative_max: 0.5, max_kpis: 10 }
    }
}

// ───────────────────────── biên dịch ─────────────────────────

/// Tùy chọn biên dịch.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Giá trị tham số truyền từ ngoài: tên → biểu thức (vd "40%"); tham số gói chuẩn: "nd335.ten".
    pub params: BTreeMap<String, String>,
    /// v4: những gì chương trình nhúng gửi; có thì kiểm tra HOST01 (§17.1). None = không kiểm tra.
    pub host: Option<crate::v4::Host>,
}

impl Options {
    pub fn with_params<I, K, V>(params: I) -> Options
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Into<String>,
    {
        Options { params: params.into_iter().map(|(k, v)| (k.into(), v.into())).collect(), host: None }
    }
}

/// Thông báo lỗi đọc tệp giống Go (`open x: no such file or directory`).
fn read_error(path: &str, e: &std::io::Error) -> String {
    let mut msg = e.to_string();
    if let Some(i) = msg.find(" (os error") {
        msg.truncate(i);
    }
    if cfg!(unix) {
        let mut c = msg.chars();
        if let Some(f) = c.next() {
            msg = f.to_lowercase().collect::<String>() + c.as_str();
        }
    }
    let op = if std::path::Path::new(path).is_dir() { "read" } else { "open" };
    format!("{} {}: {}", op, path, msg)
}

/// Đọc, phân tích và kiểm tra các tệp của một gói.
pub fn compile_files<P: AsRef<str>>(paths: &[P], opt: &Options) -> (Package, Diagnostics) {
    let mut sources = Vec::new();
    let mut d = Diagnostics::default();
    for p in paths {
        let p = p.as_ref();
        match std::fs::read(p) {
            Ok(b) => sources.push((p.to_string(), b)),
            Err(e) => d.add("PKG01", Pos::file_only(p), "", &read_error(p, &e), ""),
        }
    }
    compile_parsed(sources, d, opt)
}

/// Phân tích và kiểm tra một gói từ mã nguồn trong bộ nhớ: (tên tệp, nội dung).
pub fn compile_sources<N: AsRef<str>, S: AsRef<[u8]>>(sources: &[(N, S)], opt: &Options) -> (Package, Diagnostics) {
    let v = sources.iter().map(|(n, s)| (n.as_ref().to_string(), s.as_ref().to_vec())).collect();
    compile_parsed(v, Diagnostics::default(), opt)
}

/// Tiện cho test: một tệp từ chuỗi.
pub fn compile_source(name: &str, src: &str, opt: &Options) -> (Package, Diagnostics) {
    compile_sources(&[(name, src)], opt)
}

fn compile_parsed(sources: Vec<(String, Vec<u8>)>, mut d: Diagnostics, opt: &Options) -> (Package, Diagnostics) {
    let mut files = Vec::new();
    for (p, src) in &sources {
        let (f, errs) = syntax::parse(p, src);
        for e in errs {
            d.add(e.code, e.pos, "", &e.msg, "");
        }
        files.push(f);
    }
    if !d.list.is_empty() {
        // Có lỗi cú pháp (hoặc lỗi đọc tệp): chỉ báo các lỗi đó, không kiểm tra ngữ nghĩa trên cây dở dang.
        return syntax_only(&files, d);
    }
    let (pkg, d2) = compile(&files, opt);
    d.list.extend(d2.list);
    d.policy = d2.policy;
    (pkg, d)
}

/// Gói rỗng kèm các lỗi cú pháp (và lỗi đọc tệp).
fn syntax_only(files: &[syntax::File], mut d: Diagnostics) -> (Package, Diagnostics) {
    let pkg = Package { name: main_package(files), ..Package::default() };
    d.policy = Some(pkg.policy.clone());
    d.sort();
    (pkg, d)
}

/// Biên dịch một gói chuẩn (mỗi lần import một bản riêng).
pub(crate) fn load_std(name: &str) -> Result<Package, String> {
    let src = std_source(name).ok_or_else(|| {
        format!("không có gói chuẩn {} (có: {})", quote(&format!("kpil/{}", name)), std_packages().join(", "))
    })?;
    let file = format!("kpil/{}.kpil", name);
    let (f, errs) = syntax::parse(&file, src.as_bytes());
    if !errs.is_empty() {
        return Err(format!("lỗi nội bộ trong gói chuẩn {}: {}", name, errs[0]));
    }
    let (mut p, d) = compile(&[f], &Options::default());
    if d.count(Severity::Error) > 0 {
        return Err(format!("lỗi nội bộ trong gói chuẩn {}: {}", name, d.list[0]));
    }
    p.std = true;
    Ok(p)
}

/// Tên gói chính: gói đầu tiên không bị tệp của gói khác import (SPEC §2).
fn main_package(files: &[syntax::File]) -> String {
    let named = || files.iter().filter_map(|f| f.package.as_ref().map(|p| (f, p.name.as_str())));
    let imported: HashSet<&str> =
        named().flat_map(|(f, n)| f.imports.iter().map(|im| im.path.as_str()).filter(move |p| *p != n)).collect();
    let main = named().map(|(_, n)| n).find(|n| !imported.contains(n)).or_else(|| named().map(|(_, n)| n).next());
    main.unwrap_or("").to_string()
}

/// Kiểm tra các tệp đã phân tích: các tệp của gói chính và của các gói mà nó import.
pub fn compile(files: &[syntax::File], opt: &Options) -> (Package, Diagnostics) {
    let mut c = Checker::new(opt);
    c.pkg.name = main_package(files);
    // tách tệp của gói chính và tệp của các gói được import
    let name_of = |f: &syntax::File| f.package.as_ref().map(|p| p.name.clone());
    let wanted: HashSet<&str> = files
        .iter()
        .filter(|f| name_of(f).as_deref() == Some(c.pkg.name.as_str()))
        .flat_map(|f| f.imports.iter().map(|im| im.path.as_str()))
        .collect();
    let mut own: Vec<syntax::File> = Vec::new();
    let mut given: BTreeMap<String, Vec<syntax::File>> = BTreeMap::new();
    for f in files {
        match name_of(f) {
            Some(n) if n != c.pkg.name && wanted.contains(n.as_str()) => given.entry(n).or_default().push(f.clone()),
            _ => own.push(f.clone()),
        }
    }
    // gói được import có lỗi: chỉ báo lỗi của nó, không kiểm tra gói chính (tránh lỗi dây chuyền)
    for fs in given.values() {
        let (_, gd) = compile(fs, &Options::default());
        c.d.list.extend(gd.list.into_iter().filter(|x| x.severity == Severity::Error));
    }
    if !c.d.list.is_empty() {
        return c.finish();
    }
    let files = &own[..];
    for f in files {
        let Some(pk) = &f.package else { continue };
        if c.pkg.name != pk.name {
            let msg = format!(
                "tệp thuộc package '{}' nhưng các tệp khác thuộc '{}' — mọi tệp phải cùng một package",
                pk.name, c.pkg.name
            );
            c.add("PKG01", pk.pos.clone(), "", &msg, "");
        }
        for im in &f.imports {
            c.import_pkg(im, &given);
        }
    }
    c.collect(files);
    c.run();
    crate::v4::interpolate(&mut c.pkg);
    if let Some(h) = &opt.host {
        if !c.d.list.iter().any(|x| x.severity == Severity::Error) {
            crate::v4::check_host(&c.pkg, h, &mut c.d);
        }
    }
    c.finish()
}

impl Checker<'_> {
    fn import_pkg(&mut self, im: &syntax::Import, given: &BTreeMap<String, Vec<syntax::File>>) {
        let path = &im.path;
        let bundled = path.strip_prefix("kpil/");
        let loaded = match (bundled, given.get(path)) {
            (Some(name), _) => load_std(name),
            // mỗi lần import một bản riêng, như gói nhúng sẵn; lỗi đã báo ở compile
            (None, Some(fs)) => {
                let (mut p, _) = compile(fs, &Options::default());
                p.std = true;
                Ok(p)
            }
            (None, None) if *path == self.pkg.name => Err(format!("import {}: gói không import chính nó", quote(path))),
            (None, None) => Err(format!(
                "import {}: không có gói này trong các tệp truyền vào; truyền kèm tệp .kpil có dòng 'package {}'",
                quote(path),
                path
            )),
        };
        let p = match loaded {
            Ok(p) => p,
            Err(e) => {
                self.add("PKG01", im.pos.clone(), "", &e, "");
                return;
            }
        };
        let alias = im.name.as_ref().map(|n| n.name.clone()).unwrap_or_else(|| bundled.unwrap_or(path).to_string());
        if self.pkg.imports.contains_key(&alias) {
            let msg = format!("bí danh '{}' đã dùng cho gói khác", alias);
            self.add("PKG01", im.pos.clone(), "", &msg, "");
            return;
        }
        self.pkg.imports.insert(alias, p);
    }
}
