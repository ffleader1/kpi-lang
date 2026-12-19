//! Chẩn đoán và bảng luật — tương ứng `diag.go`.

use crate::program::Policy;
use crate::syntax::Pos;
use serde::Serialize;
use std::fmt;
use std::io::Write;

/// Mức độ của một chẩn đoán.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Off,
    Info,
    Warning,
    Error,
}

impl Severity {
    /// Tên dùng trong policy và JSON/YAML.
    pub fn key(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
            Severity::Off => "off",
        }
    }

    pub fn parse(s: &str) -> Option<Severity> {
        Some(match s {
            "error" => Severity::Error,
            "warning" => Severity::Warning,
            "info" => Severity::Info,
            "off" => Severity::Off,
            _ => return None,
        })
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Severity::Error => "LỖI",
            Severity::Warning => "CẢNH BÁO",
            Severity::Info => "GHI CHÚ",
            Severity::Off => "TẮT",
        })
    }
}

/// Một thông báo của trình kiểm tra. JSON giống hệt bản Go.
#[derive(Clone, Debug, Serialize)]
pub struct Diagnostic {
    pub code: String,
    #[serde(skip)]
    pub severity: Severity,
    #[serde(rename = "severity")]
    pub sev: String,
    pub pos: Pos,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub subject: String,
    pub message: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub hint: String,
    /// (v3) Chẩn đoán số liệu khi chấm (DAT01–DAT04) chỉ tới cái gì, để chương trình nhúng tự viết
    /// lại bằng lời và chỉ chỗ sửa mà không phải tách chữ trong message. Xem SPEC §13.1.
    #[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
    pub r#ref: Option<Ref>,
}

/// Thứ mà một chẩn đoán số liệu (hoặc ghi chú của một KPI khi chấm) nói tới.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Ref {
    /// measure | review | target | tasks | expr
    pub kind: String,
    /// measure: tên measure; review: tên part hoặc KPI chấm tay; target: tên KPI; expr: biểu thức
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// tiêu đề (tiếng Việt) của measure / part / KPI đó
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// measure: actual | plan | prev; review: các vai trò thiếu hoặc sai ("self, superior")
    #[serde(skip_serializing_if = "String::is_empty")]
    pub field: String,
    /// measure ghi theo kỳ: kỳ thiếu minh chứng hoặc số sai
    #[serde(skip_serializing_if = "String::is_empty")]
    pub period: String,
    /// KPI đang chấm khi gặp (KPI đầu tiên, nếu nhiều KPI cùng gặp một chẩn đoán)
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kpi: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kpi_title: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {} [{}] ", short_pos(&self.pos), self.severity, self.code)?;
        if !self.subject.is_empty() {
            write!(f, "{}: ", self.subject)?;
        }
        f.write_str(&self.message)
    }
}

pub(crate) fn short_pos(p: &Pos) -> String {
    let f = match p.file.rfind(['/', '\\']) {
        Some(i) => &p.file[i + 1..],
        None => p.file.as_str(),
    };
    if p.line == 0 {
        if f.is_empty() {
            return "-".into();
        }
        return f.to_string();
    }
    format!("{}:{}:{}", f, p.line, p.col)
}

/// Danh sách chẩn đoán; mức độ được áp theo policy của gói.
#[derive(Clone, Debug, Default)]
pub struct Diagnostics {
    pub list: Vec<Diagnostic>,
    pub(crate) policy: Option<Policy>,
}

impl Diagnostics {
    pub(crate) fn add(&mut self, code: &str, pos: Pos, subject: &str, msg: &str, hint: &str) {
        self.add_ref(code, pos, subject, msg, hint, None);
    }

    pub(crate) fn add_ref(&mut self, code: &str, pos: Pos, subject: &str, msg: &str, hint: &str, r: Option<Ref>) {
        let pol = self.policy.take();
        let n = self.list.len();
        self.add_with(pol.as_ref(), code, pos, subject, msg, hint);
        if self.list.len() > n {
            self.list[n].r#ref = r;
        }
        self.policy = pol;
    }

    pub(crate) fn add_with(&mut self, policy: Option<&Policy>, code: &str, pos: Pos, subject: &str, msg: &str, hint: &str) {
        let rule = rule_by_code(code);
        let mut sev = rule.map(|r| r.default).unwrap_or(Severity::Error);
        if let (Some(p), Some(r)) = (policy, rule) {
            if !r.policy.is_empty() {
                if let Some(s) = p.sev.get(r.policy) {
                    sev = *s;
                }
            }
        }
        if sev == Severity::Off {
            return;
        }
        self.list.push(Diagnostic {
            code: code.to_string(),
            severity: sev,
            sev: sev.key().to_string(),
            pos,
            subject: subject.to_string(),
            message: msg.to_string(),
            hint: hint.to_string(),
            r#ref: None,
        });
    }

    /// Đếm số chẩn đoán ở một mức.
    pub fn count(&self, s: Severity) -> usize {
        self.list.iter().filter(|d| d.severity == s).count()
    }

    /// Xếp theo tệp, dòng, cột (ổn định).
    pub fn sort(&mut self) {
        self.list.sort_by(|a, b| {
            a.pos.file.cmp(&b.pos.file).then(a.pos.line.cmp(&b.pos.line)).then(a.pos.col.cmp(&b.pos.col))
        });
    }

    /// In theo nhóm mã, mỗi nhóm tối đa 8 dòng (`full` = in hết).
    pub fn print(&self, w: &mut dyn Write, full: bool) -> std::io::Result<()> {
        let mut keys: Vec<(Severity, String)> = Vec::new();
        let mut groups: std::collections::HashMap<(Severity, String), Vec<&Diagnostic>> = Default::default();
        for x in &self.list {
            let k = (x.severity, x.code.clone());
            if !groups.contains_key(&k) {
                keys.push(k.clone());
            }
            groups.entry(k).or_default().push(x);
        }
        keys.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        for k in &keys {
            let g = &groups[k];
            let title = rule_by_code(&k.1).map(|r| r.title).unwrap_or("");
            write!(w, "\n── [{}] {} — {} ({})\n", k.0, k.1, title, g.len())?;
            let shown = if !full && g.len() > 8 { &g[..8] } else { &g[..] };
            let mut hints = std::collections::HashSet::new();
            for x in shown {
                let subj = if x.subject.is_empty() { String::new() } else { format!("{}: ", x.subject) };
                writeln!(w, "   • {:<26} {}{}", short_pos(&x.pos), subj, x.message)?;
                if !x.hint.is_empty() && hints.insert(x.hint.clone()) {
                    writeln!(w, "     ↳ {}", x.hint)?;
                }
            }
            if shown.len() < g.len() {
                writeln!(w, "   … và {} trường hợp tương tự (thêm --full để xem hết)", g.len() - shown.len())?;
            }
        }
        Ok(())
    }
}

/// Một luật kiểm tra.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    pub code: &'static str,
    pub title: &'static str,
    pub default: Severity,
    /// khóa policy điều chỉnh được; rỗng = luật cứng
    pub policy: &'static str,
}

const fn r(code: &'static str, title: &'static str, default: Severity, policy: &'static str) -> Rule {
    Rule { code, title, default, policy }
}

use Severity::{Error as E, Info as I, Warning as W};

static RULES: &[Rule] = &[
    r("SYN01", "Lỗi từ vựng (ký tự, số, chuỗi viết sai)", E, ""),
    r("SYN02", "Lỗi cú pháp", E, ""),
    r("SYN03", "Đơn vị hoặc đại lượng viết sai", E, ""),
    r("SYN04", "Dòng hoặc thuộc tính không được phép ở đây", E, ""),
    r("SYN05", "Thuộc tính khai báo hai lần", E, ""),
    r("PKG01", "Gói (package/import) không hợp lệ", E, ""),
    r("REF01", "Tên chưa được khai báo", E, ""),
    r("REF02", "Tên bị khai báo trùng", E, ""),
    r("REF03", "Tham chiếu vòng tròn", E, ""),
    r("TYP01", "Sai kiểu (số / đúng-sai / chuỗi / tập việc)", E, ""),
    r("TYP02", "Gọi hàm sai số đối số hoặc sai loại đối số", E, ""),
    r("TYP03", "Cần một giá trị hằng (tính được khi kiểm tra)", E, ""),
    r("CTX01", "Dùng sai ngữ cảnh", E, ""),
    r("UNI01", "Phép tính trên hai đại lượng khác đơn vị", E, ""),
    r("UNI02", "Đơn vị khai báo khác đơn vị suy ra từ công thức", E, ""),
    r("UNI03", "Giá trị khác đơn vị với nơi dùng", E, ""),
    r("UNI04", "Số trơn mơ hồ (cần ghi rõ % hoặc đơn vị)", E, ""),
    r("THR01", "Số ngưỡng không khớp số mức của thang", E, ""),
    r("THR02", "Thứ tự ngưỡng mâu thuẫn với chiều tích cực", E, ""),
    r("THR03", "Mục tiêu khác ngưỡng vào mức 'đạt mục tiêu'", E, ""),
    r("SCL01", "Thang mức điểm (scale) không hợp lệ", E, ""),
    r("SCL02", "Bảng xếp loại (grading) không hợp lệ", E, ""),
    r("SCL03", "Hàm chấm điểm ra ngoài thang hoặc không đơn điệu", E, ""),
    r("WGT01", "Tổng trọng số các part của org ≠ 100%", E, "weights_sum_100"),
    r("WGT02", "Tổng trọng số % các KPI trong part ≠ 100%", E, "weights_sum_100"),
    r("WGT03", "Tổng trọng số các part của template ≠ 100%", E, "weights_sum_100"),
    r("WGT04", "Tổng tỷ lệ các bên đánh giá (review) ≠ 100%", E, ""),
    r("WGT05", "Trộn hai kiểu trọng số, hoặc điểm quan trọng ngoài 1–3", E, ""),
    r("WGT06", "Quá nhiều KPI trong một part — trọng số bị pha loãng", W, "max_kpis_per_part"),
    r("PAR01", "Tham số truyền vào không tồn tại", E, ""),
    r("PAR02", "Giá trị tham số ngoài khoảng cho phép", E, ""),
    r("POL01", "Policy khai báo sai", E, ""),
    r("REQ01", "Thiếu nguồn dữ liệu", E, "require_source"),
    r("REQ02", "Thiếu tần suất đo", E, "require_frequency"),
    r("REQ03", "KPI không có cách chấm điểm (không có mục tiêu đo được)", E, "require_target"),
    r("REQ04", "Thiếu thuộc tính bắt buộc", E, ""),
    r("REQ05", "Vai trò đánh giá không hợp lệ", E, ""),
    r("FRQ01", "KPI đo dày hơn dữ liệu đầu vào", W, "frequency_consistency"),
    r("TPL01", "Hai template có thể cùng áp cho một người", E, ""),
    r("QUA01", "Phần chấm tay (review) chiếm tỷ trọng vượt trần", W, "qualitative_max"),
    r("USE01", "Khai báo nhưng không được dùng", W, "unused"),
    r("DOC01", "KPI hoặc measure thiếu mô tả đo gì (what) hoặc văn bản căn cứ (basis)", Severity::Off, "require_basis"),
    r("DOC02", "Chữ mô tả ghi cứng giá trị của một tham số", Severity::Warning, ""),
    r("HOST01", "Bộ KPI dùng thứ mà chương trình nhúng không gửi", Severity::Error, ""),
    r("DAT01", "Số liệu không hợp lệ", E, ""),
    r("DAT02", "Thiếu số liệu", E, ""),
    r("DAT03", "Không tính được (chia cho 0, tập việc rỗng…)", W, ""),
    r("DAT04", "Thiếu minh chứng bắt buộc", E, ""),
    r("DAT05", "Dữ liệu nhắc tới thứ không có trong bộ KPI", W, ""),
    r("DAT06", "Việc đã xong nhưng thiếu ngày xong", W, ""),
    r("DAT07", "Số liệu không có kỳ nên không tua được", W, ""),
    r("TPL02", "Người không khớp template nào, hoặc khớp nhiều template", W, ""),
    r("QTA01", "Vượt giới hạn tỷ lệ xếp loại (limit)", W, "quota"),
    r("CAP01", "Xếp loại bị giới hạn bởi kết quả của tổ chức", I, ""),
];

/// Danh sách luật.
pub fn rules() -> &'static [Rule] {
    RULES
}

pub(crate) fn rule_by_code(code: &str) -> Option<&'static Rule> {
    RULES.iter().find(|r| r.code == code)
}
