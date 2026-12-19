package kpil

import (
	"fmt"
	"regexp"
	"strconv"
	"time"
)

// ───────────────────────── tua số liệu về một ngày (§19) ─────────────────────────

// At trả bản sao của số liệu như đã biết ở cuối ngày `day`: việc xong sau ngày đó coi như đang làm,
// việc tạo sau ngày đó bỏ ra, kỳ kết thúc sau ngày đó bỏ ra, as_of = day. d không đổi.
// Chẩn đoán DAT07: số không có kỳ nên không tua được (giữ nguyên).
func (d *Data) At(day time.Time) (*Data, []Diagnostic, error) {
	from, to := d.Period.From.Time, d.Period.To.Time
	if day.Before(from) || day.After(to) {
		return nil, nil, fmt.Errorf("ngày %s nằm ngoài kỳ %s đến %s", day.Format(time.DateOnly), from.Format(time.DateOnly), to.Format(time.DateOnly))
	}
	c := *d
	c.AsOf = &Date{day}
	c.Tasks = nil
	for _, t := range d.Tasks {
		if t == nil || (t.Created != nil && t.Created.After(day)) {
			continue
		}
		if t.Done != nil && t.Done.After(day) {
			x := *t
			x.Done = nil
			if x.Status == "done" {
				x.Status = "doing"
			}
			x.Errors, x.Delays, x.Proof = 0, 0, false
			t = &x
		}
		c.Tasks = append(c.Tasks, t)
	}
	dd := &Diags{}
	c.Measures = d.cutAll(dd, "measures", d.Measures, day)
	c.Feeds = d.cutAll(dd, "feeds", d.Feeds, day)
	if d.PersonMeasures != nil {
		c.PersonMeasures = map[string]map[string]*MValue{}
		for _, id := range sortedKeys(d.PersonMeasures) {
			c.PersonMeasures[id] = d.cutAll(dd, "person_measures."+id, d.PersonMeasures[id], day)
		}
	}
	return &c, dd.List, nil
}

func (d *Data) cutAll(dd *Diags, where string, ms map[string]*MValue, day time.Time) map[string]*MValue {
	if ms == nil {
		return nil
	}
	out := map[string]*MValue{}
	for _, name := range sortedKeys(ms) {
		m := ms[name]
		if m == nil {
			out[name] = nil
			continue
		}
		warn := func(line int, period, msg string) {
			dd.addRef("DAT07", d.pos(line), where, fmt.Sprintf("%s.%s: %s", where, name, msg), "Ghi theo kỳ: periods: [{period: 2027-03, actual: …}, …].",
				&Ref{Kind: "measure", Name: name, Period: period})
		}
		if len(m.Periods) == 0 {
			if m.Actual != nil || m.Plan != nil {
				warn(m.Line, "", "không ghi theo kỳ (periods) nên khi tua vẫn giữ nguyên")
			}
			out[name] = m
			continue
		}
		x := *m
		x.Periods = nil
		for _, p := range m.Periods {
			if p == nil {
				continue
			}
			end, ok := periodEnd(p.Period)
			if !ok {
				warn(p.Line, p.Period, fmt.Sprintf("kỳ '%s' không đọc được nên khi tua vẫn giữ nguyên (viết 2027, 2027-Q1, 2027-03, 2027-W05 hoặc 2027-03-15)", p.Period))
			} else if end.After(day) {
				continue
			}
			x.Periods = append(x.Periods, p)
		}
		if len(x.Periods) == 0 {
			if x.Prev == nil {
				continue // chưa kỳ nào kết thúc: như chưa nhập (DAT02, không phải thiếu minh chứng)
			}
			x.Actual, x.Plan = nil, nil
		}
		out[name] = &x
	}
	return out
}

var rePeriod = regexp.MustCompile(`^(\d{4})(?:-(?:Q([1-4])|W(\d{2})|(\d{2})(?:-(\d{2}))?))?$`)

// periodEnd: ngày cuối của kỳ ghi bằng nhãn 2027, 2027-Q1, 2027-03, 2027-W05 (tuần ISO), 2027-03-15.
func periodEnd(label string) (time.Time, bool) {
	m := rePeriod.FindStringSubmatch(label)
	if m == nil {
		return time.Time{}, false
	}
	num := func(s string) int { n, _ := strconv.Atoi(s); return n }
	monthEnd := func(y, mo int) time.Time { return time.Date(y, time.Month(mo)+1, 0, 0, 0, 0, 0, time.UTC) }
	y := num(m[1])
	switch {
	case m[2] != "":
		return monthEnd(y, num(m[2])*3), true
	case m[3] != "":
		w := num(m[3])
		if w < 1 || w > 53 {
			return time.Time{}, false
		}
		jan4 := time.Date(y, 1, 4, 0, 0, 0, 0, time.UTC) // luôn thuộc tuần 1
		sunday := jan4.AddDate(0, 0, (7-int(jan4.Weekday()))%7)
		return sunday.AddDate(0, 0, (w-1)*7), true
	case m[5] != "":
		t, err := time.Parse(time.DateOnly, label)
		return t, err == nil
	case m[4] != "":
		mo := num(m[4])
		return monthEnd(y, mo), mo >= 1 && mo <= 12
	}
	return monthEnd(y, 12), true
}
