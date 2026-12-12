package kpil

import (
	"path/filepath"
	"slices"
	"testing"
)

func acme(t *testing.T) (*Package, *Data) {
	t.Helper()
	files, _ := filepath.Glob("../examples/acme/*.kpil")
	pkg, d := CompileFiles(files, Options{})
	if d.Count(Error) > 0 {
		t.Fatal(d.List)
	}
	data, err := LoadData("../examples/acme/data_2026.yaml")
	if err != nil {
		t.Fatal(err)
	}
	return pkg, data
}

func itemValue(r *EvalResult, kpi string) *float64 {
	for _, p := range r.Parts {
		for _, it := range p.Items {
			if it.KPI == kpi {
				return it.Value
			}
		}
	}
	return nil
}

// Explain dùng đúng bộ tính của Score: số việc trong các tập khớp với giá trị KPI.
func TestExplainMatchesScore(t *testing.T) {
	pkg, data := acme(t)
	r, _ := Score(pkg, data)
	ex, err := Explain(pkg, data, "CriticalOnTime", "org")
	if err != nil {
		t.Fatal(err)
	}
	if len(ex.Sets) != 2 || ex.Sets[0].Expr != "tasks.where(key && done && onTime)" || ex.Sets[1].Expr != "tasks.where(key && !cancelled)" {
		t.Fatalf("tập việc: %+v", ex.Sets)
	}
	v := itemValue(r.Org, "CriticalOnTime")
	want := 100 * float64(len(ex.Sets[0].Tasks)) / float64(len(ex.Sets[1].Tasks))
	if v == nil || *v-want > 1e-9 || want-*v > 1e-9 {
		t.Errorf("CriticalOnTime = %v, theo tập việc = %v", v, want)
	}
	for _, c := range ex.Sets[0].Tasks {
		if !slices.Contains(ex.Sets[1].Tasks, c) {
			t.Errorf("%s có ở tử số mà không có ở mẫu số", c)
		}
	}
	// một người: chỉ việc người đó là người thực hiện chính
	owner := map[string]string{}
	for _, tk := range data.Tasks {
		owner[tk.Code] = tk.Owner
	}
	ex, err = Explain(pkg, data, "Output", "plt-3")
	if err != nil {
		t.Fatal(err)
	}
	if len(ex.Sets) != 2 || len(ex.Sets[1].Tasks) == 0 {
		t.Fatalf("Output của plt-3: %+v", ex.Sets)
	}
	for _, s := range ex.Sets {
		for _, c := range s.Tasks {
			if owner[c] != "plt-3" {
				t.Errorf("%s không phải việc của plt-3", c)
			}
		}
	}
	if _, err := Explain(pkg, data, "Khong", "org"); err == nil {
		t.Error("KPI không có phải báo lỗi")
	}
	if _, err := Explain(pkg, data, "Output", "khong-co"); err == nil {
		t.Error("người không có phải báo lỗi")
	}
}

// Tập rỗng vẫn là [] (không phải null) để JSON hai bản giống nhau; lỗi tính ghi vào note.
func TestExplainEmptyAndNote(t *testing.T) {
	src := "package t\nimport \"kpil/nd335\"\ntemplate T for title == \"CV\" {\n grading = nd335.XepLoai\n part p 100% { use nd335.SoLuong }\n}\n"
	pkg, d := CompileSource("a.kpil", src, Options{})
	if d.Count(Error) > 0 {
		t.Fatal(d.List)
	}
	data, err := ParseData("d.yaml", []byte("kpil_data: 2\nperiod: {from: 2026-01-01, to: 2026-12-31}\nas_of: 2026-06-30\npeople:\n  - {id: a, name: A, title: CV, unit: X, scope: none}\ntasks: []\n"))
	if err != nil {
		t.Fatal(err)
	}
	ex, err := Explain(pkg, data, "nd335.SoLuong", "a")
	if err != nil {
		t.Fatal(err)
	}
	if len(ex.Sets) != 2 || ex.Sets[0].Tasks == nil || len(ex.Sets[0].Tasks) != 0 || ex.Note == "" {
		t.Errorf("%+v", ex)
	}
}

// Báo cáo ghi cả tham số của gói chuẩn đã import (SPEC §9).
func TestReportListsStdParams(t *testing.T) {
	src := "package t\nimport \"kpil/nd335\"\ntemplate T for title == \"CV\" {\n grading = nd335.XepLoai\n part p 100% { use nd335.ChatLuong }\n}\n"
	pkg, d := CompileSource("a.kpil", src, Options{Params: map[string]string{"nd335.mucTruMoiLoi": "50%"}})
	if d.Count(Error) > 0 {
		t.Fatal(d.List)
	}
	data, err := ParseData("d.yaml", []byte("kpil_data: 2\nperiod: {from: 2026-01-01, to: 2026-12-31}\nas_of: 2026-06-30\npeople: []\ntasks: []\n"))
	if err != nil {
		t.Fatal(err)
	}
	r, _ := Score(pkg, data)
	var got, other bool
	for _, p := range r.Params {
		if p.Name == "nd335.mucTruMoiLoi" && p.Value == "50%" && p.Overridden {
			got = true
		}
		if p.Name == "nd335.mucTruMoiLanCham" && !p.Overridden {
			other = true
		}
	}
	if !got || !other {
		t.Errorf("params: %+v", r.Params)
	}
}

// coverage đủ trọng số là đúng 1, không phải 0.9999999999999999.
func TestCoverageRounded(t *testing.T) {
	pkg, data := acme(t)
	r, _ := Score(pkg, data)
	all := append([]*EvalResult{r.Org}, r.People...)
	for _, x := range all {
		if x != nil && x.Coverage != 1 && x.Coverage > 0.999999 {
			t.Errorf("%s: coverage %v", x.Subject, x.Coverage)
		}
	}
}
