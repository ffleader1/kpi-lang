//! Tua số liệu về một ngày (§19) — tương ứng `rewind.go`.

use crate::data::{Data, Date, MValue};
use crate::diag::{Diagnostic, Diagnostics, Ref};
use std::collections::BTreeMap;

impl Data {
    /// Bản sao của số liệu như đã biết ở cuối ngày `day`: việc xong sau ngày đó coi như đang làm,
    /// việc tạo sau ngày đó bỏ ra, kỳ kết thúc sau ngày đó bỏ ra, as_of = day.
    /// Chẩn đoán DAT07: số không có kỳ nên không tua được (giữ nguyên).
    pub fn at(&self, day: Date) -> Result<(Data, Vec<Diagnostic>), String> {
        let (from, to) = (self.period.from.unwrap(), self.period.to.unwrap());
        if day < from || day > to {
            return Err(format!("ngày {} nằm ngoài kỳ {} đến {}", day, from, to));
        }
        let mut c = self.clone();
        c.as_of = Some(day);
        c.tasks.retain(|t| !matches!(t.created, Some(x) if x > day));
        for t in &mut c.tasks {
            if matches!(t.done, Some(x) if x > day) {
                t.done = None;
                if t.status == "done" {
                    t.status = "doing".into();
                }
                t.errors = 0.0;
                t.delays = 0.0;
                t.proof = false;
            }
        }
        let mut dd = Diagnostics::default();
        self.cut_all(&mut dd, "measures", &mut c.measures, day);
        self.cut_all(&mut dd, "feeds", &mut c.feeds, day);
        for (id, ms) in &mut c.person_measures {
            self.cut_all(&mut dd, &format!("person_measures.{}", id), ms, day);
        }
        Ok((c, dd.list))
    }

    fn cut_all(&self, dd: &mut Diagnostics, where_: &str, ms: &mut BTreeMap<String, Option<MValue>>, day: Date) {
        ms.retain(|name, m| {
            let Some(m) = m else { return true };
            let mut warn = |line: usize, period: &str, msg: String| {
                let r = Ref { kind: "measure".into(), name: name.clone(), period: period.into(), ..Default::default() };
                let hint = "Ghi theo kỳ: periods: [{period: 2027-03, actual: …}, …].";
                dd.add_ref("DAT07", self.pos(line), where_, &format!("{}.{}: {}", where_, name, msg), hint, Some(r));
            };
            if m.periods.is_empty() {
                if m.actual.is_some() || m.plan.is_some() {
                    warn(m.line, "", "không ghi theo kỳ (periods) nên khi tua vẫn giữ nguyên".into());
                }
                return true;
            }
            m.periods.retain(|p| match period_end(&p.period) {
                Some(end) => end <= day,
                None => {
                    let msg = format!(
                        "kỳ '{}' không đọc được nên khi tua vẫn giữ nguyên (viết 2027, 2027-Q1, 2027-03, 2027-W05 hoặc 2027-03-15)",
                        p.period
                    );
                    warn(p.line, &p.period, msg);
                    true
                }
            });
            if m.periods.is_empty() {
                if m.prev.is_none() {
                    return false; // chưa kỳ nào kết thúc: như chưa nhập (DAT02, không phải thiếu minh chứng)
                }
                m.actual = None;
                m.plan = None;
            }
            true
        });
    }
}

/// Ngày cuối của kỳ ghi bằng nhãn 2027, 2027-Q1, 2027-03, 2027-W05 (tuần ISO), 2027-03-15.
fn period_end(label: &str) -> Option<Date> {
    let num = |s: &str| -> Option<i64> { if s.bytes().all(|b| b.is_ascii_digit()) { s.parse().ok() } else { None } };
    if !label.is_ascii() || label.len() < 4 {
        return None;
    }
    let y = num(&label[..4])?;
    let month_end = |mo: i64| -> Option<Date> {
        let (ny, nm) = if mo == 12 { (y + 1, 1) } else { (y, mo + 1) };
        Some(Date::from_civil(ny, nm, 1).add_days(-1))
    };
    let rest = &label[4..];
    match rest.len() {
        0 => month_end(12),
        6 => Date::parse(label),
        3 if rest.starts_with("-Q") => num(&rest[2..]).filter(|q| (1..=4).contains(q)).and_then(|q| month_end(q * 3)),
        3 if rest.starts_with('-') => num(&rest[1..]).filter(|m| (1..=12).contains(m)).and_then(month_end),
        4 if rest.starts_with("-W") => {
            let w = num(&rest[2..]).filter(|w| (1..=53).contains(w))?;
            let jan4 = Date::from_civil(y, 1, 4); // luôn thuộc tuần 1
            let to_sunday = (7 - jan4.weekday()) % 7;
            Some(jan4.add_days(to_sunday + (w - 1) * 7))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn period_ends() {
        for (label, want) in [
            ("2027", Some("2027-12-31")),
            ("2027-Q1", Some("2027-03-31")),
            ("2027-Q4", Some("2027-12-31")),
            ("2028-02", Some("2028-02-29")),
            ("2027-12", Some("2027-12-31")),
            ("2026-W14", Some("2026-04-05")),
            ("2027-W01", Some("2027-01-10")),
            ("2027-03-15", Some("2027-03-15")),
            ("2027-02-30", None),
            ("2027-Q5", None),
            ("2027-13", None),
            ("2027-W54", None),
            ("T3", None),
            ("tháng 3", None),
            ("", None),
        ] {
            assert_eq!(period_end(label).map(|d| d.to_string()), want.map(str::to_string), "{label}");
        }
    }

    #[test]
    fn outside_the_period() {
        let d = crate::load_data("d.yaml", "kpil_data: 3\nperiod: {from: 2027-01-01, to: 2027-12-31}\n").unwrap();
        assert!(d.at(Date::parse("2028-01-01").unwrap()).is_err());
        assert!(d.at(Date::parse("2026-12-31").unwrap()).is_err());
        assert_eq!(d.at(Date::parse("2027-01-01").unwrap()).unwrap().0.as_of, Date::parse("2027-01-01"));
    }
}
