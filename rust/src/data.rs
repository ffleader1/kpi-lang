//! Tệp số liệu YAML (§11) — tương ứng `data.go`.
//!
//! Đọc chặt như bản Go (yaml.v3 với `KnownFields(true)`): khóa lạ ở `Data`, `period`, `people`,
//! `tasks` là lỗi; riêng các khối giá trị measure `{actual, plan, prev, evidence}` thì bỏ qua khóa
//! lạ (giống bản Go, vì bản Go giải mã khối này bằng bộ giải mã mới không bật KnownFields).

use crate::gofmt::quote;
use crate::syntax::{self, Expr, Pos};
use crate::units::{display_dim, pct_unit, Unit, UnitTable};
use crate::yaml::{parse_document, Decoder, Node, NodeKind};
use std::collections::BTreeMap;
use std::fmt;

/// Lỗi đọc tệp số liệu.
#[derive(Clone, Debug, PartialEq)]
pub struct DataError {
    pub message: String,
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for DataError {}

/// Một đại lượng ghi trong YAML: số (12, 1.2e9) hoặc chuỗi ("30%", "8.5 minute", "1.2e9 VND").
#[derive(Clone, Debug, Default)]
pub struct Q {
    pub raw: String,
    pub line: usize,
}

/// Giá trị một measure nhập tay trong kỳ.
#[derive(Clone, Debug, Default)]
pub struct MValue {
    pub actual: Option<Q>,
    pub plan: Option<Q>,
    pub prev: Option<Q>,
    /// đường dẫn/URL minh chứng
    pub evidence: String,
    /// (tùy chọn) số từng kỳ con, cũ → mới; measure gộp theo agg
    pub periods: Vec<PeriodValue>,
    pub line: usize,
}

/// Số của một kỳ con (vd một tháng) của measure nhập tay.
#[derive(Clone, Debug, Default)]
pub struct PeriodValue {
    /// nhãn kỳ, vd "2027-03", "2027-Q1"
    pub period: String,
    pub actual: Option<Q>,
    pub plan: Option<Q>,
    pub evidence: String,
    pub line: usize,
}

/// Ngày (yyyy-mm-dd), lưu dạng số ngày kể từ 1970-01-01.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    days: i64,
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

impl Date {
    /// Đọc ngày dạng yyyy-mm-dd (chặt như `time.Parse("2006-01-02")` của Go).
    pub fn parse(s: &str) -> Option<Date> {
        let b = s.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        let num = |r: std::ops::Range<usize>| -> Option<i64> {
            if b[r.clone()].iter().all(u8::is_ascii_digit) {
                s[r].parse().ok()
            } else {
                None
            }
        };
        let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
        if !(1..=12).contains(&m) {
            return None;
        }
        let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
        let dim = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][m as usize - 1];
        if d < 1 || d > dim {
            return None;
        }
        Some(Date { days: days_from_civil(y, m, d) })
    }

    /// Ngày 0001-01-01 (giá trị rỗng của Go).
    fn is_zero(&self) -> bool {
        *self == Date { days: days_from_civil(1, 1, 1) }
    }

    pub(crate) fn from_civil(y: i64, m: i64, d: i64) -> Date {
        Date { days: days_from_civil(y, m, d) }
    }

    pub fn add_days(&self, n: i64) -> Date {
        Date { days: self.days + n }
    }

    /// 0 = Chủ nhật … 6 = thứ Bảy (1970-01-01 là thứ Năm).
    pub(crate) fn weekday(&self) -> i64 {
        (self.days + 4).rem_euclid(7)
    }

    /// Số ngày từ `other` tới `self`.
    pub fn days_since(&self, other: &Date) -> i64 {
        self.days - other.days
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (y, m, d) = civil_from_days(self.days);
        write!(f, "{:04}-{:02}-{:02}", y, m, d)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Period {
    pub from: Option<Date>,
    pub to: Option<Date>,
}

/// Một người trong tổ chức.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub title: String,
    pub unit: String,
    /// phạm vi quản lý: none | unit | pct | all
    pub scope: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub manager: String,
    /// v4 (§17.4): loại đối tượng (vd can_bo, co_so_gd), cho điều kiện for
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// v4: thuộc tính tự do (vd khoi: P1), đọc bằng attr("khoi") trong điều kiện for
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub attrs: BTreeMap<String, String>,
}

/// Một việc (từ hệ thống theo dõi công việc).
#[derive(Clone, Debug, Default)]
pub struct Task {
    pub code: String,
    pub name: String,
    /// chien_luoc | trong_tam | thuong_xuyen | phat_sinh
    pub r#type: String,
    /// A | B | C | D
    pub group: String,
    pub tags: Vec<String>,
    pub unit: String,
    /// người thực hiện chính
    pub owner: String,
    /// người thực hiện, phối hợp
    pub people: Vec<String>,
    /// lãnh đạo phụ trách (dùng cho scope: pct)
    pub pct: String,
    /// new | doing | done | paused | cancelled
    pub status: String,
    pub due: Option<Date>,
    pub done: Option<Date>,
    pub errors: f64,
    pub delays: f64,
    /// hệ số quy đổi sản phẩm chuẩn (mặc định 1)
    pub weight: Option<f64>,
    pub key: bool,
    /// có minh chứng sản phẩm
    pub proof: bool,
    /// v6 (§19): ngày tạo việc, chỉ dùng khi tua số liệu
    pub created: Option<Date>,
}

/// Toàn bộ số liệu của một kỳ đánh giá.
#[derive(Clone, Debug, Default)]
pub struct Data {
    pub version: i64,
    /// v5: chương trình nhúng đã chọn việc của kỳ, không lọc lại (§11.3)
    pub tasks_chosen: bool,
    pub period: Period,
    pub as_of: Option<Date>,
    pub params: BTreeMap<String, String>,
    pub people: Vec<Person>,
    pub tasks: Vec<Task>,
    /// None = khóa có mặt nhưng để trống
    pub measures: BTreeMap<String, Option<MValue>>,
    pub person_measures: BTreeMap<String, BTreeMap<String, Option<MValue>>>,
    pub reviews: BTreeMap<String, BTreeMap<String, BTreeMap<String, Q>>>,
    pub targets: BTreeMap<String, BTreeMap<String, Q>>,
    /// v4: nguồn số liệu tự động (from = feed("…"))
    pub feeds: BTreeMap<String, Option<MValue>>,
    /// v6: mã phòng → tên đọc, chỉ để hiển thị (§19.3)
    pub unit_names: BTreeMap<String, String>,
    pub file: String,
}

/// Đọc tệp số liệu YAML từ đĩa (`LoadData` của Go).
pub fn load_data_file(path: &str) -> Result<Data, DataError> {
    let b = std::fs::read(path).map_err(|e| {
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
        DataError { message: format!("open {}: {}", path, msg) }
    })?;
    load_data(path, b)
}

/// Đọc số liệu từ nội dung YAML; `name` dùng trong thông báo và vị trí chẩn đoán (`ParseData` của Go).
pub fn load_data(name: &str, text: impl AsRef<[u8]>) -> Result<Data, DataError> {
    let fail = |m: String| DataError { message: format!("{}: {}", name, m) };
    let src = std::str::from_utf8(text.as_ref()).map_err(|_| fail("yaml: invalid leading UTF-8 octet".into()))?;
    let node = parse_document(src).map_err(fail)?.ok_or_else(|| fail("EOF".into()))?;
    let mut dec = Dec { d: Decoder::default(), fatal: None };
    let mut data = Data { file: name.to_string(), ..Default::default() };
    dec.data(&node, &mut data);
    if let Some(f) = dec.fatal {
        return Err(fail(f));
    }
    dec.d.finish().map_err(fail)?;
    let (Some(from), Some(to)) = (data.period.from, data.period.to) else {
        return Err(fail("thiếu period: {from: yyyy-mm-dd, to: yyyy-mm-dd}".into()));
    };
    if from.is_zero() || to.is_zero() {
        return Err(fail("thiếu period: {from: yyyy-mm-dd, to: yyyy-mm-dd}".into()));
    }
    if data.as_of.is_none() {
        data.as_of = Some(to);
    }
    Ok(data)
}

/// Bộ giải mã: lỗi kiểu (khóa lạ, sai kiểu) được gom như yaml.v3; lỗi từ bộ giải mã riêng
/// (ngày sai, đại lượng không phải scalar) làm dừng ngay.
struct Dec {
    d: Decoder,
    fatal: Option<String>,
}

impl Dec {
    fn fatal(&mut self, msg: String) {
        if self.fatal.is_none() {
            self.fatal = Some(msg);
        }
    }

    fn date(&mut self, n: &Node) -> Option<Date> {
        let v = n.scalar().unwrap_or("");
        match Date::parse(v) {
            Some(d) => Some(d),
            None => {
                self.fatal(format!("dòng {}: ngày {} phải có dạng yyyy-mm-dd", n.line, quote(v)));
                None
            }
        }
    }

    fn opt_date(&mut self, n: &Node) -> Option<Date> {
        if n.is_null() {
            return None;
        }
        self.date(n)
    }

    fn q(&mut self, n: &Node) -> Q {
        if n.is_null() {
            return Q::default();
        }
        match &n.kind {
            NodeKind::Scalar { value, .. } => Q { raw: value.clone(), line: n.line },
            _ => {
                self.fatal(format!("dòng {}: cần một con số", n.line));
                Q::default()
            }
        }
    }

    fn opt_q(&mut self, n: &Node) -> Option<Q> {
        if n.is_null() {
            return None;
        }
        Some(self.q(n))
    }

    fn strings(&mut self, n: &Node) -> Vec<String> {
        let items = self.d.seq(n, "[]string");
        items.into_iter().map(|x| self.d.string(x)).collect()
    }

    fn string_map(&mut self, n: &Node) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for (k, v, _) in self.d.map(n, "map[string]string") {
            let s = self.d.string(v);
            out.insert(k.to_string(), s);
        }
        out
    }

    fn mvalue(&mut self, n: &Node) -> Option<MValue> {
        if n.is_null() {
            return None;
        }
        let mut m = MValue { line: n.line, ..Default::default() };
        match &n.kind {
            NodeKind::Scalar { value, .. } => {
                m.actual = Some(Q { raw: value.clone(), line: n.line });
            }
            NodeKind::Map(_) => {
                for (k, v, _) in self.d.map(n, "kpil.raw") {
                    match k {
                        "actual" => m.actual = self.opt_q(v),
                        "plan" => m.plan = self.opt_q(v),
                        "prev" => m.prev = self.opt_q(v),
                        "evidence" => m.evidence = self.d.string(v),
                        "periods" => {
                            let items = self.d.seq(v, "[]*kpil.PeriodValue");
                            m.periods = items.into_iter().map(|x| self.period_value(x)).collect();
                        }
                        _ => {} // bản Go không bật KnownFields ở đây
                    }
                }
            }
            NodeKind::Seq(_) => {
                self.d.map(n, "kpil.raw");
            }
        }
        Some(m)
    }

    fn period_value(&mut self, n: &Node) -> PeriodValue {
        let mut p = PeriodValue { line: n.line, ..Default::default() };
        for (k, v, _) in self.d.map(n, "kpil.raw") {
            match k {
                "period" => p.period = self.d.string(v),
                "actual" => p.actual = self.opt_q(v),
                "plan" => p.plan = self.opt_q(v),
                "evidence" => p.evidence = self.d.string(v),
                _ => {} // như MValue: bản Go không bật KnownFields ở đây
            }
        }
        p
    }

    fn mvalues(&mut self, n: &Node) -> BTreeMap<String, Option<MValue>> {
        let mut out = BTreeMap::new();
        for (k, v, _) in self.d.map(n, "map[string]*kpil.MValue") {
            let m = self.mvalue(v);
            out.insert(k.to_string(), m);
        }
        out
    }

    fn qmap(&mut self, n: &Node) -> BTreeMap<String, Q> {
        let mut out = BTreeMap::new();
        for (k, v, _) in self.d.map(n, "map[string]kpil.Q") {
            let q = self.q(v);
            out.insert(k.to_string(), q);
        }
        out
    }

    fn period(&mut self, n: &Node) -> Period {
        let mut p = Period::default();
        for (k, v, line) in self.d.map(n, "kpil.Period") {
            match k {
                "from" => p.from = Some(if v.is_null() { Date { days: days_from_civil(1, 1, 1) } } else { self.date(v).unwrap_or(Date { days: 0 }) }),
                "to" => p.to = Some(if v.is_null() { Date { days: days_from_civil(1, 1, 1) } } else { self.date(v).unwrap_or(Date { days: 0 }) }),
                _ => self.d.unknown_field(line, k, "kpil.Period"),
            }
        }
        p
    }

    fn person(&mut self, n: &Node) -> Person {
        let mut p = Person::default();
        for (k, v, line) in self.d.map(n, "kpil.Person") {
            match k {
                "id" => p.id = self.d.string(v),
                "name" => p.name = self.d.string(v),
                "title" => p.title = self.d.string(v),
                "unit" => p.unit = self.d.string(v),
                "scope" => p.scope = self.d.string(v),
                "manager" => p.manager = self.d.string(v),
                "kind" => p.kind = self.d.string(v),
                "attrs" => p.attrs = self.string_map(v),
                _ => self.d.unknown_field(line, k, "kpil.Person"),
            }
        }
        p
    }

    fn task(&mut self, n: &Node) -> Task {
        let mut t = Task::default();
        for (k, v, line) in self.d.map(n, "kpil.Task") {
            match k {
                "code" => t.code = self.d.string(v),
                "name" => t.name = self.d.string(v),
                "type" => t.r#type = self.d.string(v),
                "group" => t.group = self.d.string(v),
                "tags" => t.tags = self.strings(v),
                "unit" => t.unit = self.d.string(v),
                "owner" => t.owner = self.d.string(v),
                "people" => t.people = self.strings(v),
                "pct" => t.pct = self.d.string(v),
                "status" => t.status = self.d.string(v),
                "due" => t.due = self.opt_date(v),
                "done" => t.done = self.opt_date(v),
                "errors" => t.errors = self.d.float(v).unwrap_or(0.0),
                "delays" => t.delays = self.d.float(v).unwrap_or(0.0),
                "weight" => t.weight = self.d.float(v),
                "key" => t.key = self.d.bool(v).unwrap_or(false),
                "proof" => t.proof = self.d.bool(v).unwrap_or(false),
                "created" => t.created = self.opt_date(v),
                _ => self.d.unknown_field(line, k, "kpil.Task"),
            }
        }
        t
    }

    fn data(&mut self, n: &Node, d: &mut Data) {
        for (k, v, line) in self.d.map(n, "kpil.Data") {
            match k {
                "kpil_data" => d.version = self.d.int(v).unwrap_or(0),
                "tasks_chosen" => d.tasks_chosen = self.d.bool(v).unwrap_or(false),
                "period" => d.period = self.period(v),
                "as_of" => d.as_of = self.opt_date(v),
                "params" => d.params = self.string_map(v),
                "unit_names" => d.unit_names = self.string_map(v),
                "people" => {
                    let items = self.d.seq(v, "[]*kpil.Person");
                    d.people = items.into_iter().map(|x| self.person(x)).collect();
                }
                "tasks" => {
                    let items = self.d.seq(v, "[]*kpil.Task");
                    d.tasks = items.into_iter().map(|x| self.task(x)).collect();
                }
                "measures" => d.measures = self.mvalues(v),
                "feeds" => d.feeds = self.mvalues(v),
                "person_measures" => {
                    for (pk, pv, _) in self.d.map(v, "map[string]map[string]*kpil.MValue") {
                        let m = self.mvalues(pv);
                        d.person_measures.insert(pk.to_string(), m);
                    }
                }
                "reviews" => {
                    for (sk, sv, _) in self.d.map(v, "map[string]map[string]map[string]kpil.Q") {
                        let mut items = BTreeMap::new();
                        for (ik, iv, _) in self.d.map(sv, "map[string]map[string]kpil.Q") {
                            let q = self.qmap(iv);
                            items.insert(ik.to_string(), q);
                        }
                        d.reviews.insert(sk.to_string(), items);
                    }
                }
                "targets" => {
                    for (sk, sv, _) in self.d.map(v, "map[string]map[string]kpil.Q") {
                        let q = self.qmap(sv);
                        d.targets.insert(sk.to_string(), q);
                    }
                }
                _ => self.d.unknown_field(line, k, "kpil.Data"),
            }
        }
    }
}

impl Data {
    pub(crate) fn pos(&self, line: usize) -> Pos {
        Pos { file: self.file.clone(), line, col: 1 }
    }

    /// Việc thuộc kỳ: hạn trong kỳ, hoặc xong trong kỳ, hoặc còn mở mà đã quá hạn từ trước.
    pub fn tasks_in_period(&self) -> Vec<&Task> {
        if self.tasks_chosen {
            return self.tasks.iter().collect();
        }
        let (from, to) = (self.period.from.unwrap(), self.period.to.unwrap());
        let inp = |t: &Option<Date>| matches!(t, Some(d) if *d >= from && *d <= to);
        self.tasks
            .iter()
            .filter(|t| {
                let open = t.status != "done" && t.status != "cancelled";
                inp(&t.due) || inp(&t.done) || (open && matches!(t.due, Some(d) if d < from))
            })
            .collect()
    }
}

// ───────────────────────── đại lượng ─────────────────────────

fn is_ws(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{c}' | '\r' | ' ')
}

/// Khớp `^\s*([+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?)\s*(%|.*?)\s*$` (như regexp của bản Go).
fn match_qty(raw: &str) -> Option<(&str, &str)> {
    let s = raw.trim_start_matches(is_ws);
    let b = s.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let digits = |i: &mut usize| {
        let st = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i - st
    };
    if i < b.len() && b[i].is_ascii_digit() {
        digits(&mut i);
        if i < b.len() && b[i] == b'.' {
            i += 1;
            digits(&mut i);
        }
    } else if i + 1 < b.len() && b[i] == b'.' && b[i + 1].is_ascii_digit() {
        i += 1;
        digits(&mut i);
    } else {
        return None;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        if digits(&mut j) > 0 {
            i = j;
        }
    }
    let num = &s[..i];
    let rest = s[i..].trim_start_matches(is_ws).trim_end_matches(is_ws);
    if rest.contains('\n') {
        return None;
    }
    Some((num, rest))
}

impl UnitTable {
    /// Đọc "30%", "48 hour", "1.2e9 VND", "8.5" theo đơn vị mong đợi. Số trơn được hiểu theo đơn vị
    /// mong đợi, trừ khi đơn vị mong đợi là % (mơ hồ).
    pub fn quantity(&self, raw: &str, want: &Unit) -> Result<f64, String> {
        let Some((num, unit_text)) = match_qty(raw) else {
            return Err(format!("{} không phải một con số (vd 30%, 48 hour, 1.2e9 VND)", quote(raw)));
        };
        let v = match crate::syntax::parser::go_parse_float(num) {
            Ok(v) => v,
            Err(_) => return Err(format!("{} không phải số hợp lệ", quote(num))),
        };
        if unit_text.is_empty() {
            if want.dim.dimensionless() && want.scale != 1.0 {
                return Err(format!("số trơn {} mơ hồ với đơn vị {} — ghi rõ, vd \"{}%\"", quote(raw), want, num));
            }
            return Ok(v * want.scale);
        }
        let unit = if unit_text == "%" {
            pct_unit()
        } else {
            let (ue, errs) = syntax::parse_expr("", &format!("1 ({})", unit_text));
            match ue {
                Expr::Number(n) if errs.is_empty() && n.unit.is_some() => self.from_expr(n.unit.as_ref().unwrap())?,
                _ => return Err(format!("đơn vị {} viết sai", quote(unit_text))),
            }
        };
        if unit.dim != want.dim {
            return Err(format!("{} có đơn vị {}, cần {}", quote(raw), display_dim(&unit), display_dim(want)));
        }
        Ok(v * unit.scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::builtin;

    #[test]
    fn quantities() {
        let ut = UnitTable::new();
        let hour = ut.parse("hour").unwrap();
        let vnd = ut.parse("VND").unwrap();
        let pct = builtin("pct").unwrap();
        let cases: Vec<(&str, &Unit, f64, bool)> = vec![
            ("48", &hour, 48.0 * 3600.0, false),
            ("2 day", &hour, 2.0 * 86400.0, false),
            ("1.2e9 VND", &vnd, 1.2e9, false),
            ("30%", &pct, 0.3, false),
            (" 30 % ", &pct, 0.3, false),
            ("30", &pct, 0.0, true),
            ("5 VND", &hour, 0.0, true),
            ("abc", &hour, 0.0, true),
            ("5 khongco", &hour, 0.0, true),
            ("1e999", &hour, 0.0, true),
        ];
        for (raw, want, v, bad) in cases {
            match ut.quantity(raw, want) {
                Ok(x) => {
                    assert!(!bad, "{:?} phải lỗi", raw);
                    assert!((x - v).abs() < 1e-6, "{:?} = {}", raw, x);
                }
                Err(e) => assert!(bad, "{:?}: {}", raw, e),
            }
        }
    }

    #[test]
    fn dates() {
        assert_eq!(Date::parse("2026-02-28").unwrap().to_string(), "2026-02-28");
        assert!(Date::parse("2026-02-29").is_none());
        assert!(Date::parse("2024-02-29").is_some());
        assert!(Date::parse("2026-1-01").is_none());
        assert_eq!(Date::parse("2026-03-01").unwrap().days_since(&Date::parse("2026-02-01").unwrap()), 28);
        assert_eq!(Date::parse("1970-01-01").unwrap().days, 0);
    }

    #[test]
    fn unknown_key_rejected() {
        let e = load_data("x.yaml", "kpil_data: 2\nperiod: {from: 2026-01-01, to: 2026-12-31}\npeople:\n  - {id: a, titel: CV}\n").unwrap_err();
        assert!(e.message.contains("titel"), "{}", e);
        assert!(load_data("x.yaml", "kpil_data: 2\n").is_err(), "thiếu period phải lỗi");
    }
}
