package kpil

import (
	"testing"
	"time"
)

func TestPeriodEnd(t *testing.T) {
	for label, want := range map[string]string{
		"2027": "2027-12-31", "2027-Q1": "2027-03-31", "2027-Q4": "2027-12-31", "2028-02": "2028-02-29", "2027-12": "2027-12-31",
		"2026-W14": "2026-04-05", "2027-W01": "2027-01-10", "2027-03-15": "2027-03-15",
		"2027-02-30": "", "2027-Q5": "", "2027-13": "", "2027-W54": "", "T3": "", "tháng 3": "", "": "",
	} {
		got := ""
		if e, ok := periodEnd(label); ok {
			got = e.Format(time.DateOnly)
		}
		if got != want {
			t.Errorf("periodEnd(%q) = %q, muốn %q", label, got, want)
		}
	}
}

func TestAtKeepsTheOriginal(t *testing.T) {
	d, err := ParseData("d.yaml", []byte("kpil_data: 3\nperiod: {from: 2027-01-01, to: 2027-12-31}\ntasks:\n  - {code: A, status: done, due: 2027-05-31, done: 2027-08-01, errors: 1, proof: true}\nmeasures:\n  m:\n    periods:\n      - {period: 2027-08, actual: 1}\n"))
	if err != nil {
		t.Fatal(err)
	}
	day := func(s string) time.Time { x, _ := time.Parse(time.DateOnly, s); return x }
	c, _, err := d.At(day("2027-06-30"))
	if err != nil {
		t.Fatal(err)
	}
	if x := c.Tasks[0]; x.Status != "doing" || x.Done != nil || x.Errors != 0 || x.Proof || c.Measures["m"] != nil {
		t.Errorf("chưa tua đúng: %+v", x)
	}
	if x := d.Tasks[0]; x.Status != "done" || x.Done == nil || x.Errors != 1 || !x.Proof || len(d.Measures["m"].Periods) != 1 || !d.AsOf.Equal(day("2027-12-31")) {
		t.Errorf("At làm đổi số liệu gốc: %+v", x)
	}
	for _, s := range []string{"2026-12-31", "2028-01-01"} {
		if _, _, err := d.At(day(s)); err == nil {
			t.Errorf("ngày %s ngoài kỳ phải là lỗi", s)
		}
	}
}
