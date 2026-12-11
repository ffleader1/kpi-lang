package kpil

import (
	"fmt"
	"math"
	"sort"
)

// ScoreValue chấm KPI theo levels: trả (level 1-based, điểm 0..1.2).
//
// Với ngưỡng b₁…bₙ₋₁ (từ level thấp nhất lên), σ = +1 nếu up, −1 nếu down; x = σ·v; cᵢ = σ·bᵢ.
//  1. level = số cᵢ mà x ≥ cᵢ (giá trị đúng bằng ngưỡng thuộc level cao hơn), cộng 1;
//  2. nội suy tuyến tính trong khoảng của level; level đầu/cuối có đầu mở lấy độ rộng bằng level kề bên;
//  3. điểm = lo + p·(hi−lo) của level trong scale, làm tròn XUỐNG theo step.
func ScoreValue(k *KPI, v float64) (int, float64) {
	sc := k.Scale
	n := len(k.Thresholds)
	sign := 1.0
	if k.Direction == "down" {
		sign = -1
	}
	b := make([]float64, n)
	for i, t := range k.Thresholds {
		b[i] = sign * t
	}
	x := sign * v
	lvl := 0
	for _, bi := range b {
		if x+1e-9*math.Max(1, math.Abs(bi)) >= bi {
			lvl++
		}
	}
	var lo, hi float64
	switch {
	case n == 1:
		w := math.Max(math.Abs(b[0])*0.1, 1)
		if lvl == 0 {
			lo, hi = b[0]-w, b[0]
		} else {
			lo, hi = b[0], b[0]+w
		}
	case lvl == 0:
		lo, hi = b[0]-(b[1]-b[0]), b[0]
	case lvl == n:
		lo, hi = b[n-1], b[n-1]+(b[n-1]-b[n-2])
	default:
		lo, hi = b[lvl-1], b[lvl]
	}
	p := 1.0
	if hi-lo > 0 {
		p = math.Min(1, math.Max(0, (x-lo)/(hi-lo)))
	}
	L := sc.Levels[lvl]
	s := L.Lo + p*(L.Hi-L.Lo)
	s = math.Floor(s/sc.Step+1e-9) * sc.Step
	return lvl + 1, math.Max(L.Lo, math.Min(L.Hi, s))
}

// VerifyScoring chứng minh ba tính chất của hàm chấm theo levels cho MỌI giá trị thực:
// (a) điểm nằm trong [điểm thấp nhất, điểm cao nhất] của scale; (b) đơn điệu không giảm theo chiều
// tích cực; (c) đạt được mọi level. Hàm tuyến tính từng khúc với điểm gãy tại các ngưỡng, và phép làm
// tròn xuống là đơn điệu, nên kiểm tra tại mọi điểm gãy, hai bên điểm gãy và hai đầu miền là đủ.
func VerifyScoring(k *KPI) string {
	sc := k.Scale
	n := len(k.Thresholds)
	span := 1.0
	if n > 1 {
		span = math.Abs(k.Thresholds[n-1] - k.Thresholds[0])
	}
	if span == 0 {
		span = 1
	}
	var pts []float64
	for _, t := range k.Thresholds {
		d := span * 1e-6
		pts = append(pts, t-d, t, t+d)
	}
	for i := 1; i < n; i++ {
		pts = append(pts, (k.Thresholds[i-1]+k.Thresholds[i])/2)
	}
	lo, hi := k.Thresholds[0], k.Thresholds[n-1]
	if lo > hi {
		lo, hi = hi, lo
	}
	pts = append(pts, lo-3*span, hi+3*span, lo-span/2, hi+span/2)
	sort.Float64s(pts)
	if k.Direction == "down" {
		for i, j := 0, len(pts)-1; i < j; i, j = i+1, j-1 {
			pts[i], pts[j] = pts[j], pts[i]
		}
	}
	minS, maxS := sc.Levels[0].Lo, sc.Levels[len(sc.Levels)-1].Hi
	prev := math.Inf(-1)
	hit := map[int]bool{}
	scale := k.Unit.Scale
	if scale == 0 {
		scale = 1
	}
	for _, x := range pts {
		lv, s := ScoreValue(k, x)
		hit[lv] = true
		if s < minS-eps || s > maxS+eps {
			return fmt.Sprintf("giá trị %s cho điểm %s, ngoài thang [%s, %s]", fmtNum(x/scale, 4), pct(s), pct(minS), pct(maxS))
		}
		if s+eps < prev {
			return fmt.Sprintf("điểm giảm khi kết quả tốt lên (tại %s)", fmtNum(x/scale, 4))
		}
		prev = math.Max(prev, s)
	}
	for i := 1; i <= len(sc.Levels); i++ {
		if !hit[i] {
			return fmt.Sprintf("không giá trị nào đạt được level %d", i)
		}
	}
	return ""
}

// levelOfScore: level của một điểm theo scale (dùng để hiển thị).
func levelOfScore(sc *Scale, s float64) int {
	lvl := 1
	for i, L := range sc.Levels {
		if s+eps >= L.Lo {
			lvl = i + 1
		}
	}
	return lvl
}
