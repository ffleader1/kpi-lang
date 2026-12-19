package kpil

import (
	"fmt"
	"math"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"testing"
	"time"

	"gopkg.in/yaml.v3"
)

// Bộ kiểm thử tuân thủ: tests/conformance/NNN-ten/{*.kpil, data.yaml?, expect.yaml}.
// Định dạng mô tả trong tests/conformance/README.md. Sinh lại bằng tools/gen_conformance.py.

type expectFile struct {
	Desc      string                        `yaml:"desc"`
	Params    map[string]string             `yaml:"params"`
	At        string                        `yaml:"at"` // v6: tua số liệu tới ngày này rồi chấm (§19)
	Diags     []string                      `yaml:"diags"`
	DataDiags []string                      `yaml:"data_diags"`
	DataRefs  []string                      `yaml:"data_refs"`
	Scores    map[string]*float64           `yaml:"scores"`
	Grades    map[string]string             `yaml:"grades"`
	Items     map[string]map[string]float64 `yaml:"items"`
	Parts     map[string]*float64           `yaml:"parts"`
	Host      *Host                         `yaml:"host"`     // v4: Options.Host
	WhatHas   map[string]string             `yaml:"what_has"` // v4: tên → đoạn phải có trong what + " " + note
}

type diagSpec struct {
	sev, code string
	line, col int
	raw       string
}

func parseSpec(s string) (diagSpec, error) {
	f := strings.Fields(s)
	if len(f) != 2 {
		return diagSpec{}, fmt.Errorf("chẩn đoán mong đợi %q phải có dạng \"error REF01@3:5\"", s)
	}
	d := diagSpec{sev: f[0], raw: s}
	code, pos, _ := strings.Cut(f[1], "@")
	d.code = code
	if pos != "" {
		l, c, hasCol := strings.Cut(pos, ":")
		var err error
		if d.line, err = strconv.Atoi(l); err != nil {
			return d, err
		}
		if hasCol {
			if d.col, err = strconv.Atoi(c); err != nil {
				return d, err
			}
		}
	}
	return d, nil
}

func (s diagSpec) matches(d Diagnostic) bool {
	return d.Severity.Key() == s.sev && d.Code == s.code &&
		(s.line == 0 || d.Pos.Line == s.line) && (s.col == 0 || d.Pos.Col == s.col)
}

// matchDiags so khớp đúng tập (multiset) chẩn đoán; trả mô tả sai khác.
func matchDiags(want []string, got []Diagnostic) []string {
	var specs []diagSpec
	var problems []string
	for _, w := range want {
		s, err := parseSpec(w)
		if err != nil {
			problems = append(problems, err.Error())
			continue
		}
		specs = append(specs, s)
	}
	// khớp các mong đợi cụ thể (có vị trí) trước
	sort.SliceStable(specs, func(i, j int) bool { return specs[i].col*1000+specs[i].line > specs[j].col*1000+specs[j].line })
	used := make([]bool, len(got))
	for _, s := range specs {
		found := false
		for i, d := range got {
			if !used[i] && s.matches(d) {
				used[i], found = true, true
				break
			}
		}
		if !found {
			problems = append(problems, "thiếu: "+s.raw)
		}
	}
	for i, d := range got {
		if !used[i] {
			problems = append(problems, fmt.Sprintf("thừa: %s %s@%d:%d — %s: %s", d.Severity.Key(), d.Code, d.Pos.Line, d.Pos.Col, d.Subject, d.Message))
		}
	}
	return problems
}

// matchRefs: mỗi dòng "MÃ kind[:name[:field]]" phải có một chẩn đoán cùng mã mà ref khớp
// (name, field chỉ so khi có ghi). Xem tests/conformance/README.md.
func matchRefs(want []string, got []Diagnostic) []string {
	var problems []string
	for _, w := range want {
		code, rest, ok := strings.Cut(w, " ")
		if !ok {
			problems = append(problems, fmt.Sprintf("ref mong đợi %q phải có dạng \"DAT02 measure:ten:actual\"", w))
			continue
		}
		f := strings.SplitN(rest, ":", 3)
		found := false
		for _, d := range got {
			r := d.Ref
			if d.Code != code || r == nil || r.Kind != f[0] {
				continue
			}
			if (len(f) > 1 && r.Name != f[1]) || (len(f) > 2 && r.Field != f[2]) {
				continue
			}
			found = true
			break
		}
		if !found {
			problems = append(problems, "thiếu ref: "+w)
		}
	}
	return problems
}

// metaText: what + " " + note của khai báo tên `name` ("K" hoặc "nd335.ChatLuong").
func metaText(pkg *Package, name string) string {
	p, n := pkg, name
	if alias, rest, ok := strings.Cut(name, "."); ok {
		p, n = pkg.Imports[alias], rest
		if p == nil {
			return ""
		}
	}
	var m Meta
	switch x := p.names[n].(type) {
	case *KPI:
		return x.What + " " + x.Note // trường IR đọc
	case *Measure:
		m = x.Meta
	case *Param:
		m = x.Meta
	}
	return m.What + " " + m.Note
}

func near(a, b float64) bool { return math.Abs(a-b) < 1e-6 }

func fmtp(p *float64) string {
	if p == nil {
		return "không có"
	}
	return strconv.FormatFloat(*p, 'g', 10, 64)
}

func TestConformance(t *testing.T) {
	dirs, _ := filepath.Glob("../tests/conformance/[0-9]*")
	if len(dirs) < 100 {
		t.Fatalf("chỉ thấy %d ca kiểm thử tuân thủ (cần ≥ 100) — chạy python3 tools/gen_conformance.py", len(dirs))
	}
	for _, dir := range dirs {
		dir := dir
		t.Run(filepath.Base(dir), func(t *testing.T) {
			b, err := os.ReadFile(filepath.Join(dir, "expect.yaml"))
			if err != nil {
				t.Fatal(err)
			}
			var exp expectFile
			dec := yaml.NewDecoder(strings.NewReader(string(b)))
			dec.KnownFields(true)
			if err := dec.Decode(&exp); err != nil {
				t.Fatalf("expect.yaml: %v", err)
			}
			files, _ := filepath.Glob(filepath.Join(dir, "*.kpil"))
			sort.Strings(files)
			var data *Data
			params := map[string]string{}
			if _, err := os.Stat(filepath.Join(dir, "data.yaml")); err == nil {
				data, err = LoadData(filepath.Join(dir, "data.yaml"))
				if err != nil {
					t.Fatalf("data.yaml: %v", err)
				}
				for k, v := range data.Params {
					params[k] = v
				}
			}
			for k, v := range exp.Params {
				params[k] = v
			}
			pkg, d := CompileFiles(files, Options{Params: params, Host: exp.Host})
			if p := matchDiags(exp.Diags, d.List); len(p) > 0 {
				t.Errorf("%s\nchẩn đoán khi kiểm tra không khớp:\n  %s", exp.Desc, strings.Join(p, "\n  "))
			}
			for _, name := range sortedKeys(exp.WhatHas) {
				if got := metaText(pkg, name); !strings.Contains(got, exp.WhatHas[name]) {
					t.Errorf("%s\nwhat/note của %s là %q, cần có %q", exp.Desc, name, got, exp.WhatHas[name])
				}
			}
			if data == nil {
				return
			}
			if d.Count(Error) > 0 {
				t.Fatalf("có số liệu nhưng chương trình còn lỗi")
			}
			var cut []Diagnostic
			if exp.At != "" {
				day, err := time.Parse(time.DateOnly, exp.At)
				if err != nil {
					t.Fatal(err)
				}
				if data, cut, err = data.At(day); err != nil {
					t.Fatal(err)
				}
			}
			r, dd := Score(pkg, data)
			dd.List = append(cut, dd.List...)
			if p := matchDiags(exp.DataDiags, dd.List); len(p) > 0 {
				t.Errorf("%s\nchẩn đoán khi chấm không khớp:\n  %s", exp.Desc, strings.Join(p, "\n  "))
			}
			if p := matchRefs(exp.DataRefs, dd.List); len(p) > 0 {
				t.Errorf("%s\nref của chẩn đoán khi chấm không khớp:\n  %s", exp.Desc, strings.Join(p, "\n  "))
			}
			subjects := map[string]*EvalResult{}
			if r.Org != nil {
				subjects["org"] = r.Org
			}
			for _, p := range r.People {
				subjects[p.Subject] = p
			}
			for sid, want := range exp.Scores {
				res := subjects[sid]
				var got *float64
				if res != nil {
					got = res.Score
				}
				if (want == nil) != (got == nil) || (want != nil && !near(*want, *got)) {
					t.Errorf("điểm của %s = %s, muốn %s", sid, fmtp(got), fmtp(want))
				}
			}
			for sid, want := range exp.Grades {
				res := subjects[sid]
				if res == nil || res.Grade != want {
					g := "(không có)"
					if res != nil {
						g = res.Grade
					}
					t.Errorf("xếp loại của %s = %q, muốn %q", sid, g, want)
				}
			}
			for key, want := range exp.Parts {
				sid, pname, _ := strings.Cut(key, "/")
				var got *float64
				found := false
				if res := subjects[sid]; res != nil {
					for _, p := range res.Parts {
						if p.Name == pname {
							got, found = p.Score, true
						}
					}
				}
				if !found {
					t.Errorf("không có part %s", key)
				} else if (want == nil) != (got == nil) || (want != nil && !near(*want, *got)) {
					t.Errorf("điểm part %s = %s, muốn %s", key, fmtp(got), fmtp(want))
				}
			}
			for key, want := range exp.Items {
				parts := strings.SplitN(key, "/", 3)
				if len(parts) != 3 {
					t.Errorf("khóa items %q phải có dạng chủ-thể/part/kpi", key)
					continue
				}
				var it *ItemResult
				if res := subjects[parts[0]]; res != nil {
					for _, p := range res.Parts {
						if p.Name == parts[1] {
							for i := range p.Items {
								if p.Items[i].KPI == parts[2] {
									it = &p.Items[i]
								}
							}
						}
					}
				}
				if it == nil {
					t.Errorf("không có KPI %s trong kết quả", key)
					continue
				}
				for field, w := range want {
					var got *float64
					switch field {
					case "value":
						got = it.Value
					case "score":
						got = it.Score
					case "level":
						l := float64(it.Level)
						got = &l
					default:
						t.Errorf("trường lạ %q trong items", field)
						continue
					}
					if got == nil || !near(*got, w) {
						t.Errorf("%s.%s = %s, muốn %v (%s)", key, field, fmtp(got), w, it.Note)
					}
				}
			}
		})
	}
}
