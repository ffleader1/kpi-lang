//! Chấm KPI theo levels và chứng minh tính chất của hàm chấm — tương ứng `scoring.go`.

use crate::check::{pct, EPS};
use crate::gofmt::{go_max, go_min};
use crate::program::{Kpi, Scale};
use crate::units::fmt_num;

/// Chấm KPI theo levels: trả (level 1-based, điểm 0..1.2).
///
/// Với ngưỡng b₁…bₙ₋₁, σ = +1 nếu up, −1 nếu down; x = σ·v; cᵢ = σ·bᵢ:
/// 1. level = số cᵢ mà x ≥ cᵢ, cộng 1;
/// 2. nội suy tuyến tính trong khoảng của level (level đầu/cuối lấy độ rộng bằng level kề bên);
/// 3. điểm = lo + p·(hi−lo) của level trong scale, làm tròn XUỐNG theo step.
pub fn score_value(k: &Kpi, v: f64) -> (usize, f64) {
    let sc = k.scale.as_ref().expect("KPI chấm theo levels phải có scale");
    score_value_in(sc, &k.thresholds, &k.direction, v)
}

fn score_value_in(sc: &Scale, thresholds: &[f64], direction: &str, v: f64) -> (usize, f64) {
    let n = thresholds.len();
    let sign = if direction == "down" { -1.0 } else { 1.0 };
    let b: Vec<f64> = thresholds.iter().map(|t| sign * t).collect();
    let x = sign * v;
    let mut lvl = 0usize;
    for &bi in &b {
        if x + 1e-9 * go_max(bi.abs(), 1.0) >= bi {
            lvl += 1;
        }
    }
    let (lo, hi) = if n == 1 {
        let w = go_max(b[0].abs() * 0.1, 1.0);
        if lvl == 0 {
            (b[0] - w, b[0])
        } else {
            (b[0], b[0] + w)
        }
    } else if lvl == 0 {
        (b[0] - (b[1] - b[0]), b[0])
    } else if lvl == n {
        (b[n - 1], b[n - 1] + (b[n - 1] - b[n - 2]))
    } else {
        (b[lvl - 1], b[lvl])
    };
    let mut p = 1.0;
    if hi - lo > 0.0 {
        p = go_max(0.0, go_min(1.0, (x - lo) / (hi - lo)));
    }
    let l = &sc.levels[lvl];
    let mut s = l.lo + p * (l.hi - l.lo);
    s = (s / sc.step + 1e-9).floor() * sc.step;
    (lvl + 1, go_max(l.lo, go_min(l.hi, s)))
}

/// Chứng minh ba tính chất của hàm chấm theo levels cho MỌI giá trị thực: (a) điểm nằm trong
/// thang; (b) đơn điệu không giảm theo chiều tích cực; (c) đạt được mọi level. Trả chuỗi rỗng nếu đúng.
pub fn verify_scoring(k: &Kpi) -> String {
    let sc = k.scale.as_ref().expect("KPI chấm theo levels phải có scale");
    let t = &k.thresholds;
    let n = t.len();
    let mut span = 1.0;
    if n > 1 {
        span = (t[n - 1] - t[0]).abs();
    }
    if span == 0.0 {
        span = 1.0;
    }
    let mut pts = Vec::new();
    for &x in t {
        let d = span * 1e-6;
        pts.extend([x - d, x, x + d]);
    }
    for i in 1..n {
        pts.push((t[i - 1] + t[i]) / 2.0);
    }
    let (mut lo, mut hi) = (t[0], t[n - 1]);
    if lo > hi {
        std::mem::swap(&mut lo, &mut hi);
    }
    pts.extend([lo - 3.0 * span, hi + 3.0 * span, lo - span / 2.0, hi + span / 2.0]);
    pts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    if k.direction == "down" {
        pts.reverse();
    }
    let min_s = sc.levels[0].lo;
    let max_s = sc.levels[sc.levels.len() - 1].hi;
    let mut prev = f64::NEG_INFINITY;
    let mut hit = vec![false; sc.levels.len() + 1];
    let scale = if k.unit.scale == 0.0 { 1.0 } else { k.unit.scale };
    for &x in &pts {
        let (lv, s) = score_value_in(sc, t, &k.direction, x);
        hit[lv] = true;
        if s < min_s - EPS || s > max_s + EPS {
            return format!("giá trị {} cho điểm {}, ngoài thang [{}, {}]", fmt_num(x / scale, 4), pct(s), pct(min_s), pct(max_s));
        }
        if s + EPS < prev {
            return format!("điểm giảm khi kết quả tốt lên (tại {})", fmt_num(x / scale, 4));
        }
        prev = go_max(prev, s);
    }
    for (i, h) in hit.iter().enumerate().skip(1) {
        if !h {
            return format!("không giá trị nào đạt được level {}", i);
        }
    }
    String::new()
}

/// Level của một điểm theo scale (dùng để hiển thị).
pub(crate) fn level_of_score(sc: &Scale, s: f64) -> usize {
    let mut lvl = 1;
    for (i, l) in sc.levels.iter().enumerate() {
        if s + EPS >= l.lo {
            lvl = i + 1;
        }
    }
    lvl
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::program::Level;
    use crate::syntax::{BlockDecl, Kind, Pos};

    fn kpi(sc: Scale, dir: &str, th: Vec<f64>) -> Kpi {
        let decl = BlockDecl { pos: Pos::default(), kind: Kind::Kpi, name: None, title: None, unit: None, weight: None, selector: None, body: None };
        let mut k = Kpi::new("K".into(), String::new(), Pos::default(), "t", decl, false);
        k.mode = "levels".into();
        k.scale = Some(sc);
        k.direction = dir.into();
        k.thresholds = th;
        k
    }

    /// PRNG nhỏ (xorshift) để test không cần crate ngoài.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn intn(&mut self, n: u64) -> u64 {
            self.next() % n
        }
        fn float(&mut self) -> f64 {
            (self.next() >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    /// Với thang và ngưỡng ngẫu nhiên hợp lệ, hàm chấm phải: nằm trong thang, đơn điệu, đạt mọi
    /// level, đúng bằng ngưỡng thì thuộc level cao hơn — và verify_scoring phải đồng ý.
    #[test]
    fn scoring_properties() {
        let mut rng = Rng(335);
        for iter in 0..400 {
            let n_levels = 2 + rng.intn(5) as usize;
            let step = [0.01, 0.05, 0.1][rng.intn(3) as usize];
            let mut levels = Vec::new();
            let mut lo = 0.0;
            for i in 0..n_levels {
                let width = (1 + rng.intn(4)) as f64 * step;
                levels.push(Level { name: ((b'A' + i as u8) as char).to_string(), lo, hi: lo + width, target: false, pos: Pos::default() });
                lo = lo + width + step;
            }
            let sc = Scale { name: "S".into(), pos: Pos::default(), levels, step, target: 0 };
            let dir = ["up", "down"][rng.intn(2) as usize];
            let mut th = Vec::new();
            let mut x = rng.float() * 100.0 - 50.0;
            for _ in 0..n_levels - 1 {
                x += 0.5 + rng.float() * 20.0;
                th.push(x);
            }
            if dir == "down" {
                th.reverse();
            }
            let k = kpi(sc.clone(), dir, th.clone());
            assert_eq!(verify_scoring(&k), "", "lần {}", iter);
            let (min_s, max_s) = (sc.levels[0].lo, sc.levels[n_levels - 1].hi);
            let mut seen = std::collections::HashSet::new();
            let mut prev = f64::NEG_INFINITY;
            let (mut a, mut b) = (th[0], th[th.len() - 1]);
            if a > b {
                std::mem::swap(&mut a, &mut b);
            }
            let span = b - a + 10.0;
            for i in 0..=2000 {
                let v = if dir == "down" {
                    b + span - 3.0 * span * i as f64 / 2000.0
                } else {
                    a - span + 3.0 * span * i as f64 / 2000.0
                };
                let (lvl, s) = score_value(&k, v);
                assert!(s >= min_s - 1e-9 && s <= max_s + 1e-9, "ngoài thang");
                assert!(s >= prev - 1e-9, "không đơn điệu tại {}", v);
                prev = s;
                seen.insert(lvl);
                let l = &sc.levels[lvl - 1];
                assert!(s >= l.lo - 1e-9 && s <= l.hi + 1e-9);
                let r = s / step;
                assert!((r - r.round()).abs() <= 1e-6 || (s - l.lo).abs() <= 1e-9 || (s - l.hi).abs() <= 1e-9);
            }
            assert_eq!(seen.len(), n_levels);
            for (i, &b) in th.iter().enumerate() {
                assert_eq!(score_value(&k, b).0, i + 2, "đúng bằng ngưỡng phải thuộc level cao hơn");
            }
        }
    }

    #[test]
    fn verify_scoring_detects_bad_thresholds() {
        let sc = Scale {
            name: "S".into(),
            pos: Pos::default(),
            step: 0.1,
            target: 0,
            levels: vec![
                Level { name: "A".into(), lo: 0.6, hi: 1.0, target: false, pos: Pos::default() },
                Level { name: "B".into(), lo: 0.0, hi: 0.5, target: false, pos: Pos::default() },
            ],
        };
        assert_ne!(verify_scoring(&kpi(sc, "up", vec![0.8])), "");
    }
}
