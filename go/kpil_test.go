package kpil

import (
	"encoding/json"
	"math"
	"math/rand"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"testing"

	"gopkg.in/yaml.v3"
)

// ─────────────────────────── ví dụ trong repo ───────────────────────────

// exampleDirs: mỗi thư mục con của examples/ là một gói (trừ ví dụ cố ý sai: errors, sai).
func exampleDirs(t *testing.T) []string {
	dirs, _ := filepath.Glob("../examples/*")
	var out []string
	for _, d := range dirs {
		if st, err := os.Stat(d); err == nil && st.IsDir() && filepath.Base(d) != "sai" && filepath.Base(d) != "errors" {
			out = append(out, d)
		}
	}
	if len(out) == 0 {
		t.Fatal("không thấy thư mục ví dụ nào")
	}
	return out
}

func TestExamplesCheckClean(t *testing.T) {
	for _, dir := range exampleDirs(t) {
		files, _ := filepath.Glob(filepath.Join(dir, "*.kpil"))
		_, d := CompileFiles(files, Options{})
		for _, x := range d.List {
			if x.Severity >= Warning {
				t.Errorf("%s: %s", dir, x)
			}
		}
	}
}

func TestExamplesScore(t *testing.T) {
	for _, dir := range exampleDirs(t) {
		files, _ := filepath.Glob(filepath.Join(dir, "*.kpil"))
		datas, _ := filepath.Glob(filepath.Join(dir, "*.yaml"))
		pkg, d := CompileFiles(files, Options{})
		if d.Count(Error) > 0 {
			t.Fatalf("%s còn lỗi", dir)
		}
		for _, df := range datas {
			data, err := LoadData(df)
			if err != nil {
				t.Fatalf("%s: %v", df, err)
			}
			r, dd := Score(pkg, data)
			if dd.Count(Error) > 0 {
				for _, x := range dd.List {
					t.Errorf("%s: %s", df, x)
				}
			}
			if pkg.Org != nil && (r.Org == nil || r.Org.Score == nil) {
				t.Errorf("%s: tổ chức không có điểm", df)
			}
			for _, p := range r.People {
				if p.Score == nil || *p.Score < 0 || *p.Score > 1.2+1e-9 {
					t.Errorf("%s: %s có điểm bất thường %v", df, p.Subject, fmtp(p.Score))
				}
				if p.Grade == "" {
					t.Errorf("%s: %s chưa được xếp loại", df, p.Subject)
				}
			}
			if txt := r.Text("all"); !strings.Contains(txt, "KẾT QUẢ KPI") {
				t.Errorf("%s: báo cáo chữ thiếu tiêu đề", df)
			}
		}
	}
}

func TestExampleWrong(t *testing.T) {
	_, d := CompileFiles([]string{"../examples/errors/errors.kpil"}, Options{})
	got := map[string]int{}
	for _, x := range d.List {
		got[x.Severity.Key()+" "+x.Code]++
	}
	want := map[string]int{
		"error CTX01": 1, "error REQ01": 1, "error REQ03": 1, "error REQ05": 1, "error THR01": 1, "error THR02": 1,
		"error TPL01": 1, "error UNI01": 1, "error UNI02": 1, "error WGT01": 1, "error WGT04": 1, "error WGT05": 1,
		"warning FRQ01": 1, "warning USE01": 3,
	}
	if !mapsEqual(got, want) {
		t.Errorf("errors.kpil:\n  được %v\n  muốn %v", got, want)
	}
	_, d = CompileFiles([]string{"../examples/errors/syntax_errors.kpil"}, Options{})
	got = map[string]int{}
	for _, x := range d.List {
		got[x.Code]++
	}
	if !mapsEqual(got, map[string]int{"SYN01": 3, "SYN02": 3}) {
		t.Errorf("syntax_errors.kpil: %v", got)
	}
}

func mapsEqual(a, b map[string]int) bool {
	if len(a) != len(b) {
		return false
	}
	for k, v := range a {
		if b[k] != v {
			return false
		}
	}
	return true
}

// Ví dụ acme: đổi 60/40 → 50/50 chỉ bằng tham số, không sửa tệp; kết quả phải đổi theo.
func TestParamOverride(t *testing.T) {
	files, _ := filepath.Glob("../examples/acme/*.kpil")
	data, err := LoadData("../examples/acme/data_2026.yaml")
	if err != nil {
		t.Fatal(err)
	}
	score := func(params map[string]string) *Report {
		pkg, d := CompileFiles(files, Options{Params: params})
		if d.Count(Error) > 0 {
			t.Fatalf("params %v: %v", params, d.List)
		}
		r, _ := Score(pkg, data)
		return r
	}
	a := score(nil)
	b := score(map[string]string{"orgShare": "50%"})
	if len(a.People) == 0 || len(a.People) != len(b.People) {
		t.Fatalf("số người: %d / %d", len(a.People), len(b.People))
	}
	changed := 0
	for i := range a.People {
		if a.People[i].Score != nil && b.People[i].Score != nil && math.Abs(*a.People[i].Score-*b.People[i].Score) > 1e-9 {
			changed++
		}
	}
	if changed == 0 {
		t.Error("đổi orgShare mà không điểm cá nhân nào thay đổi")
	}
	var shown bool
	for _, p := range b.Params {
		if p.Name == "orgShare" && p.Overridden && p.Value == "50%" {
			shown = true
		}
	}
	if !shown {
		t.Errorf("báo cáo không ghi tham số truyền vào: %+v", b.Params)
	}
	// ngoài khoảng cho phép
	_, d := CompileFiles(files, Options{Params: map[string]string{"orgShare": "120%"}})
	if d.Count(Error) != 1 || d.List[0].Code != "PAR02" {
		t.Errorf("120%% phải bị PAR02: %v", d.List)
	}
	// tăng mức trừ mỗi lỗi
	c := score(map[string]string{"penaltyPerDefect": "100%"})
	lower := 0
	for i := range a.People {
		if a.People[i].Score != nil && c.People[i].Score != nil && *c.People[i].Score < *a.People[i].Score-1e-9 {
			lower++
		}
	}
	if lower == 0 {
		t.Error("tăng mức trừ mỗi lỗi lên 100% mà không ai bị giảm điểm")
	}
}

// Mỗi lần import gói chuẩn là một bản riêng: tham số truyền vào lần trước không rò sang lần sau.
func TestStdOverrideDoesNotLeak(t *testing.T) {
	src := "package t\nimport \"kpil/nd335\"\ntemplate T for title == \"CV\" {\n grading = nd335.XepLoai\n part p 100% { use nd335.ChatLuong }\n}\n"
	p1, d := CompileSource("a.kpil", src, Options{Params: map[string]string{"nd335.mucTruMoiLoi": "50%"}})
	if d.Count(Error) > 0 {
		t.Fatal(d.List)
	}
	p2, _ := CompileSource("a.kpil", src, Options{})
	v1 := p1.Imports["nd335"].Lookup("mucTruMoiLoi").(*Param).Value
	v2 := p2.Imports["nd335"].Lookup("mucTruMoiLoi").(*Param).Value
	if v1 != 0.5 || v2 != 0.25 {
		t.Errorf("mucTruMoiLoi: %v / %v, muốn 0.5 / 0.25", v1, v2)
	}
}

func TestStdPackagesCompile(t *testing.T) {
	names := StdPackages()
	if len(names) == 0 {
		t.Fatal("không có gói chuẩn")
	}
	for _, n := range names {
		p, err := loadStd(n)
		if err != nil {
			t.Errorf("%s: %v", n, err)
			continue
		}
		for _, k := range p.KPIs {
			if k.Mode == "levels" {
				if msg := VerifyScoring(k); msg != "" {
					t.Errorf("%s.%s: %s", n, k.Name, msg)
				}
			}
		}
	}
}

// ─────────────────────────── chấm theo levels: tính chất ───────────────────────────

// Với thang và ngưỡng ngẫu nhiên hợp lệ, hàm chấm phải: (a) nằm trong thang, (b) đơn điệu theo
// chiều tích cực, (c) đạt mọi level, (d) đúng bằng ngưỡng thì thuộc level cao hơn — và VerifyScoring
// (chứng minh tại điểm gãy) phải đồng ý với kiểm tra dày đặc.
func TestScoringProperties(t *testing.T) {
	rng := rand.New(rand.NewSource(335))
	for iter := 0; iter < 400; iter++ {
		nLevels := 2 + rng.Intn(5)
		step := []float64{0.01, 0.05, 0.1}[rng.Intn(3)]
		sc := &Scale{Name: "S", Step: step}
		lo := 0.0
		for i := 0; i < nLevels; i++ {
			width := float64(1+rng.Intn(4)) * step
			L := &Level{Name: string(rune('A' + i)), Lo: lo, Hi: lo + width}
			sc.Levels = append(sc.Levels, L)
			lo = L.Hi + step
		}
		dir := []string{"up", "down"}[rng.Intn(2)]
		th := make([]float64, nLevels-1)
		x := rng.Float64()*100 - 50
		for i := range th {
			x += 0.5 + rng.Float64()*20
			th[i] = x
		}
		if dir == "down" {
			for i, j := 0, len(th)-1; i < j; i, j = i+1, j-1 {
				th[i], th[j] = th[j], th[i]
			}
		}
		k := &KPI{Name: "K", Mode: "levels", Scale: sc, Direction: dir, Thresholds: th}
		if msg := VerifyScoring(k); msg != "" {
			t.Fatalf("lần %d: VerifyScoring báo lỗi với đầu vào hợp lệ: %s", iter, msg)
		}
		sign := 1.0
		if dir == "down" {
			sign = -1
		}
		minS, maxS := sc.Levels[0].Lo, sc.Levels[nLevels-1].Hi
		seen := map[int]bool{}
		prev := math.Inf(-1)
		a, b := th[0], th[len(th)-1]
		if a > b {
			a, b = b, a
		}
		span := b - a + 10
		for i := 0; i <= 2000; i++ {
			v := a - span + 3*span*float64(i)/2000
			if sign < 0 {
				v = b + span - 3*span*float64(i)/2000 // đi theo chiều tích cực
			}
			lvl, s := ScoreValue(k, v)
			if s < minS-1e-9 || s > maxS+1e-9 {
				t.Fatalf("điểm %v ngoài thang [%v, %v]", s, minS, maxS)
			}
			if s < prev-1e-9 {
				t.Fatalf("không đơn điệu tại v=%v (%v < %v)", v, s, prev)
			}
			prev = s
			seen[lvl] = true
			L := sc.Levels[lvl-1]
			if s < L.Lo-1e-9 || s > L.Hi+1e-9 {
				t.Fatalf("điểm %v ngoài khoảng của level %d [%v, %v]", s, lvl, L.Lo, L.Hi)
			}
			// làm tròn theo step
			if r := s / step; math.Abs(r-math.Round(r)) > 1e-6 && math.Abs(s-L.Lo) > 1e-9 && math.Abs(s-L.Hi) > 1e-9 {
				t.Fatalf("điểm %v không là bội số của step %v", s, step)
			}
		}
		if len(seen) != nLevels {
			t.Fatalf("chỉ đạt %d/%d level", len(seen), nLevels)
		}
		for i, b := range th {
			lvl, _ := ScoreValue(k, b)
			if lvl != i+2 {
				t.Fatalf("giá trị đúng bằng ngưỡng %d (%v) phải thuộc level %d, được %d", i+1, b, i+2, lvl)
			}
		}
	}
}

func TestVerifyScoringDetectsBadThresholds(t *testing.T) {
	// thang có level cao hơn lại điểm thấp hơn → hàm chấm không đơn điệu
	sc := &Scale{Name: "S", Step: 0.1, Levels: []*Level{{Name: "A", Lo: 0.6, Hi: 1}, {Name: "B", Lo: 0, Hi: 0.5}}}
	k := &KPI{Name: "K", Mode: "levels", Scale: sc, Direction: "up", Thresholds: []float64{0.8}}
	if VerifyScoring(k) == "" {
		t.Error("hàm chấm không đơn điệu mà VerifyScoring không phát hiện")
	}
}

// ─────────────────────────── đơn vị ───────────────────────────

func TestUnits(t *testing.T) {
	ut := NewUnitTable()
	cases := []struct {
		expr  string
		scale float64
		dim   string
	}{
		{"VND", 1, "VND"},
		{"hour", 3600, "thời gian"},
		{"day", 86400, "thời gian"},
		{"km/hour", 1000.0 / 3600, "độ dài/thời gian"},
		{"VND/employee", 1, ""},
		{"%", 0.01, ""},
		{"m2", 1, "độ dài^2"},
		{"kWh/m2", 1, "năng lượng/độ dài^2"},
	}
	for _, c := range cases {
		u, err := ut.Parse(c.expr)
		if c.expr == "VND/employee" {
			if err == nil {
				t.Errorf("employee chưa khai báo mà không lỗi")
			}
			continue
		}
		if err != nil {
			t.Errorf("%s: %v", c.expr, err)
			continue
		}
		if math.Abs(u.Scale-c.scale)/c.scale > 1e-12 {
			t.Errorf("%s: scale %v, muốn %v", c.expr, u.Scale, c.scale)
		}
		if c.dim != "" && u.Dim.String() != c.dim {
			t.Errorf("%s: dim %s, muốn %s", c.expr, u.Dim, c.dim)
		}
	}
}

func TestDataQuantities(t *testing.T) {
	ut := NewUnitTable()
	hour, _ := ut.Parse("hour")
	vnd, _ := ut.Parse("VND")
	pct := builtinUnits["pct"]
	cases := []struct {
		raw  string
		want Unit
		v    float64
		bad  bool
	}{
		{"48", hour, 48 * 3600, false},
		{"2 day", hour, 2 * 86400, false},
		{"1.2e9 VND", vnd, 1.2e9, false},
		{"30%", pct, 0.3, false},
		{"30", pct, 0, true},     // số trơn mơ hồ với %
		{"5 VND", hour, 0, true}, // sai thứ nguyên
		{"abc", hour, 0, true},
		{"5 khongco", hour, 0, true},
	}
	for _, c := range cases {
		v, msg := ut.quantity(c.raw, c.want)
		if c.bad != (msg != "") {
			t.Errorf("%q: lỗi = %q", c.raw, msg)
			continue
		}
		if !c.bad && math.Abs(v-c.v) > 1e-6 {
			t.Errorf("%q = %v, muốn %v", c.raw, v, c.v)
		}
	}
}

func TestDataUnknownKeyRejected(t *testing.T) {
	_, err := ParseData("x.yaml", []byte("kpil_data: 2\nperiod: {from: 2026-01-01, to: 2026-12-31}\npeople:\n  - {id: a, titel: CV}\n"))
	if err == nil || !strings.Contains(err.Error(), "titel") {
		t.Errorf("khóa gõ sai phải bị từ chối: %v", err)
	}
	_, err = ParseData("x.yaml", []byte("kpil_data: 2\n"))
	if err == nil {
		t.Error("thiếu period phải lỗi")
	}
}

// ─────────────────────────── IR ───────────────────────────

func TestIR(t *testing.T) {
	files, _ := filepath.Glob("../examples/acme/*.kpil")
	pkg, d := CompileFiles(files, Options{Params: map[string]string{"orgShare": "50%"}})
	if d.Count(Error) > 0 {
		t.Fatal(d.List)
	}
	ir := BuildIR(pkg)
	j1, err := json.Marshal(ir)
	if err != nil {
		t.Fatal(err)
	}
	j2, _ := json.Marshal(BuildIR(pkg))
	if string(j1) != string(j2) {
		t.Error("IR không ổn định giữa hai lần dựng")
	}
	var m map[string]any
	if err := json.Unmarshal(j1, &m); err != nil {
		t.Fatal(err)
	}
	for _, k := range []string{"kpil_ir", "package", "params", "measures", "kpis", "org", "templates"} {
		if _, ok := m[k]; !ok {
			t.Errorf("IR thiếu khóa %q", k)
		}
	}
	// tham số truyền vào phải nằm trong IR
	found := false
	for _, p := range ir.Params {
		if v, ok := p.Value.(float64); p.Name == "orgShare" && ok && math.Abs(v-0.5) < 1e-12 {
			found = true
		}
	}
	if !found {
		t.Error("IR không mang giá trị tham số truyền vào")
	}
	if _, err := yaml.Marshal(ir); err != nil {
		t.Error(err)
	}
	// gói chuẩn đã import nằm trong khóa std
	sp, d := CompileSource("s.kpil", "package s\nimport \"kpil/nd335\"\ntemplate T for title == \"CV\" {\n grading = nd335.XepLoai\n part p 100% { use nd335.ChatLuong }\n}\n", Options{})
	if d.Count(Error) > 0 {
		t.Fatal(d.List)
	}
	if BuildIR(sp).Std["nd335"] == nil {
		t.Error("IR thiếu gói chuẩn nd335")
	}
}

// ─────────────────────────── chẩn đoán ───────────────────────────

func TestRulesTable(t *testing.T) {
	seen := map[string]bool{}
	for _, r := range Rules() {
		if seen[r.Code] {
			t.Errorf("mã %s trùng", r.Code)
		}
		seen[r.Code] = true
		if r.Title == "" {
			t.Errorf("%s thiếu tiêu đề", r.Code)
		}
	}
	// mọi mã dùng trong mã nguồn phải có trong bảng luật
	srcs, _ := filepath.Glob("*.go")
	var codes []string
	for _, f := range srcs {
		if strings.HasSuffix(f, "_test.go") {
			continue
		}
		b, _ := os.ReadFile(f)
		s := string(b)
		for i := 0; i+7 <= len(s); i++ {
			if s[i] == '"' && i+7 < len(s) && s[i+6] == '"' && isCode(s[i+1:i+6]) {
				codes = append(codes, s[i+1:i+6])
			}
		}
	}
	sort.Strings(codes)
	for _, c := range codes {
		if !seen[c] {
			t.Errorf("mã %s dùng trong mã nguồn nhưng không có trong bảng luật", c)
		}
	}
}

func isCode(s string) bool {
	if len(s) != 5 {
		return false
	}
	for i := 0; i < 3; i++ {
		if s[i] < 'A' || s[i] > 'Z' {
			return false
		}
	}
	return s[3] >= '0' && s[3] <= '9' && s[4] >= '0' && s[4] <= '9'
}

func TestPolicyChangesSeverity(t *testing.T) {
	base := "package t\ngrading G {\n \"A\" >= 50%\n \"B\" < 50%\n}\nkpi K {\n formula = tasks.where(done).count() / tasks.count()\n score = value\n}\norg O {\n grading = G\n part p 90% { use K }\n}\n"
	_, d := CompileSource("a.kpil", base, Options{})
	if d.Count(Error) != 1 {
		t.Fatalf("mặc định WGT01 là lỗi: %v", d.List)
	}
	_, d = CompileSource("a.kpil", base+"policy {\n weights_sum_100 = warning\n weights_mismatch = normalize\n}\n", Options{})
	if d.Count(Error) != 0 || d.Count(Warning) != 1 {
		t.Fatalf("policy hạ WGT01 xuống cảnh báo: %v", d.List)
	}
	_, d = CompileSource("a.kpil", base+"policy {\n weights_sum_100 = off\n weights_mismatch = as_is\n}\n", Options{})
	if len(d.List) != 0 {
		t.Fatalf("policy tắt WGT01: %v", d.List)
	}
}
