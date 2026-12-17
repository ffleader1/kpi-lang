package syntax

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// sexpr in cây biểu thức dạng đầy đủ ngoặc để kiểm tra độ ưu tiên và tính kết hợp.
func sexpr(e Expr) string {
	switch x := e.(type) {
	case *Ident:
		return x.Name
	case *NumberLit:
		s := x.Raw
		if x.Unit != nil {
			s += "[" + unitString(x.Unit) + "]"
		}
		return s
	case *StringLit:
		return "\"" + x.Value + "\""
	case *BoolLit:
		if x.Value {
			return "true"
		}
		return "false"
	case *ListLit:
		var a []string
		for _, y := range x.Elems {
			a = append(a, sexpr(y))
		}
		return "[" + strings.Join(a, " ") + "]"
	case *MapLit:
		var a []string
		for _, en := range x.Entries {
			a = append(a, en.Key.Name+":"+sexpr(en.Value))
		}
		return "{" + strings.Join(a, " ") + "}"
	case *UnaryExpr:
		return "(" + x.Op.String() + sexpr(x.X) + ")"
	case *BinaryExpr:
		return "(" + sexpr(x.X) + " " + x.Op.String() + " " + sexpr(x.Y) + ")"
	case *CallExpr:
		var a []string
		for _, y := range x.Args {
			a = append(a, sexpr(y))
		}
		return sexpr(x.Fun) + "(" + strings.Join(a, " ") + ")"
	case *SelectorExpr:
		return sexpr(x.X) + "." + x.Sel.Name
	case *ParenExpr:
		return sexpr(x.X) // ngoặc chỉ để nhóm
	case *RangeExpr:
		return sexpr(x.Lo) + ".." + sexpr(x.Hi)
	case nil:
		return "<nil>"
	}
	return "?"
}

func unitString(u *UnitExpr) string {
	var a []string
	for _, t := range u.Terms {
		s := t.Name
		if t.Pow != 1 {
			s += "^" + itoa(t.Pow)
		}
		a = append(a, s)
	}
	return strings.Join(a, " ")
}

func itoa(n int) string {
	if n < 0 {
		return "-" + itoa(-n)
	}
	if n < 10 {
		return string(rune('0' + n))
	}
	return itoa(n/10) + string(rune('0'+n%10))
}

func TestExprPrecedence(t *testing.T) {
	cases := []struct{ src, want string }{
		{`a + b * c`, `(a + (b * c))`},
		{`(a + b) * c`, `((a + b) * c)`},
		{`a - b - c`, `((a - b) - c)`},
		{`a / b / c`, `((a / b) / c)`},
		{`a * b / c * d`, `(((a * b) / c) * d)`},
		{`-a * b`, `((-a) * b)`},
		{`- - a`, `(-(-a))`},
		{`!a && b`, `((!a) && b)`},
		{`a || b && c`, `(a || (b && c))`},
		{`a && b || c && d`, `((a && b) || (c && d))`},
		{`a < b && c >= d`, `((a < b) && (c >= d))`},
		{`a + 1 < b * 2`, `((a + 1) < (b * 2))`},
		{`a == b || c != d`, `((a == b) || (c != d))`},
		{`title in ["TP", "PTP"] && unit == "X"`, `((title in ["TP" "PTP"]) && (unit == "X"))`},
		{`!done`, `(!done)`},
		{`tasks.where(done && onTime).count()`, `tasks.where((done && onTime)).count()`},
		{`tasks.where(isOwner).sum(weight) / tasks.count()`, `(tasks.where(isOwner).sum(weight) / tasks.count())`},
		{`nd335.SoLuong`, `nd335.SoLuong`},
		{`min(a, b, c)`, `min(a b c)`},
		{`f()`, `f()`},
		{`f(a)(b)`, `f(a)(b)`},
		{`max(0, 1 - 25% * errors)`, `max(0 (1 - (25% * errors)))`},
		{`30%`, `30%`},
		{`48 hour`, `48[hour]`},
		{`1.5 km`, `1.5[km]`},
		{`80000 (VND/employee)`, `80000[VND employee^-1]`},
		{`5 (m^2)`, `5[m^2]`},
		{`5 (kWh/m^2)`, `5[kWh m^-2]`},
		{`5 km / 1 hour`, `(5[km] / 1[hour])`},
		{`2 * 3 km`, `(2 * 3[km])`},
		{`[1, 2, 3,]`, `[1 2 3]`},
		{`[]`, `[]`},
		{`{self: 30%, manager: 70%}`, `{self:30% manager:70%}`},
		{`{}`, `{}`},
		{`"chuỗi"`, `"chuỗi"`},
		{`true && false`, `(true && false)`},
		{`tag("NQ57") || key`, `(tag("NQ57") || key)`},
		{`a + b
			+ c`[:5], `(a + b)`},
	}
	for _, c := range cases {
		x, errs := ParseExpr("e", c.src)
		if len(errs) > 0 {
			t.Errorf("%q: lỗi %v", c.src, errs)
			continue
		}
		if got := sexpr(x); got != c.want {
			t.Errorf("%q:\n  được %s\n  muốn %s", c.src, got, c.want)
		}
	}
}

func TestExprMultiline(t *testing.T) {
	// trong ngoặc tròn/vuông/nhọn xuống dòng tự do (dấu phẩy cuối được phép)
	for _, s := range []string{
		"f(\n a,\n b,\n)",
		"[\n 1,\n 2,\n]",
		"{\n self: 30%,\n manager: 70%,\n}",
		"tasks.where(\n done && onTime,\n).count()",
	} {
		if _, errs := ParseExpr("e", s); len(errs) > 0 {
			t.Errorf("%q: %v", s, errs)
		}
	}
}

func TestExprErrors(t *testing.T) {
	cases := []struct {
		src       string
		code      string
		line, col int
		msg       string
	}{
		{`a +`, "SYN02", 1, 4, "biểu thức"},
		{`a < b < c`, "SYN02", 1, 7, "so sánh"},
		{`a == b == c`, "SYN02", 1, 8, "so sánh"},
		{`(a + b`, "SYN02", 1, 7, ")"},
		{`f(a b)`, "SYN02", 1, 5, ""},
		{`{self = 30%}`, "SYN02", 1, 7, ":"},
		{`{1: 2}`, "SYN02", 1, 2, "tên"},
		{`[1, 2`, "SYN02", 1, 6, "]"},
		{"[1,\n 2\n", "SYN02", 2, 3, "]"},
		{`a b`, "SYN02", 1, 3, "thừa"},
		{`*a`, "SYN02", 1, 1, ""},
		{`1.`, "SYN02", 1, 3, "tên"},
		{`a.`, "SYN02", 1, 3, ""},
		{`a.1`, "SYN02", 1, 2, "thừa"},
		{`5 (VND/`, "SYN02", 1, 8, ""},
	}
	for _, c := range cases {
		_, errs := ParseExpr("e", c.src)
		if len(errs) == 0 {
			t.Errorf("%q: cần lỗi, không có", c.src)
			continue
		}
		e := errs[0]
		if e.Code != c.code || e.Pos.Line != c.line || e.Pos.Col != c.col || !strings.Contains(e.Msg, c.msg) {
			t.Errorf("%q: được [%s] %d:%d %q; muốn [%s] %d:%d chứa %q", c.src, e.Code, e.Pos.Line, e.Pos.Col, e.Msg, c.code, c.line, c.col, c.msg)
		}
	}
}

const sample = `// tệp mẫu đủ mọi loại khai báo
package mau

import "kpil/nd335"
import n "kpil/nd335"

unit vong, ve
unit trieuDong = 1000000 VND

param a "Tham số a" = 30% in 0%..100%
param b = 2

policy {
	weights_sum_100 = warning
	max_kpis_per_part = 8
}

scale S {
	level "Kém" 0%..60%
	level "Đạt" 80%..100% target
	step = 10%
}

grading G {
	"Tốt" >= 80%
	"Đạt" >= 50%
	"Kém" < 50%
	limit "Tốt" <= 20% of "Đạt"
}

measure m "Đại lượng" (vong/hour) {
	from = input
	every = month
	source = "Sổ"
}

kpi K "Chỉ tiêu" {
	formula = m
	unit = vong/hour
	direction = up
	scale = S
	levels = [1 (vong/hour), 2 (vong/hour)]
}

org O "Tổ chức" {
	grading = G
	part p1 "Phần 1" 70% {
		use K weight 2
		kpi L "Cục bộ" weight 1 {
			formula = tasks.where(done).count() / tasks.count()
			score = value
		}
	}
	part p2 "Phần 2" 30% {
		review = {self: 30%, superior: 70%}
	}
}

template T "Khuôn" for title in ["CV", "CVC"] && unit == "X" {
	grading = G
	part q "Q" 100% {
		use nd335.SoLuong
	}
}
`

func TestParseSample(t *testing.T) {
	f, errs := Parse("mau.kpil", []byte(sample))
	if len(errs) > 0 {
		t.Fatalf("lỗi: %v", errs)
	}
	if f.Package == nil || f.Package.Name != "mau" {
		t.Fatalf("package = %v", f.Package)
	}
	if len(f.Imports) != 2 || f.Imports[0].Path != "kpil/nd335" || f.Imports[1].Name == nil || f.Imports[1].Name.Name != "n" {
		t.Fatalf("imports = %+v", f.Imports)
	}
	var kinds []string
	for _, d := range f.Decls {
		switch x := d.(type) {
		case *UnitDecl:
			kinds = append(kinds, "unit")
		case *ParamDecl:
			kinds = append(kinds, "param:"+x.Name.Name)
		case *BlockDecl:
			n := ""
			if x.Name != nil {
				n = ":" + x.Name.Name
			}
			kinds = append(kinds, x.Kind.String()+n)
		}
	}
	want := "unit unit param:a param:b policy scale:S grading:G measure:m kpi:K org:O template:T"
	if got := strings.Join(kinds, " "); got != want {
		t.Fatalf("khai báo:\n  được %s\n  muốn %s", got, want)
	}
	// kiểm vài chi tiết
	pa := f.Decls[2].(*ParamDecl)
	if pa.Title == nil || pa.Title.Value != "Tham số a" || pa.Range == nil || sexpr(pa.Default) != "30%" {
		t.Errorf("param a sai: %+v", pa)
	}
	u := f.Decls[1].(*UnitDecl)
	if len(u.Items) != 1 || u.Items[0].Name.Name != "trieuDong" || sexpr(u.Items[0].Value) != "1000000[VND]" {
		t.Errorf("unit alias sai")
	}
	m := f.Decls[7].(*BlockDecl)
	if unitString(m.Unit) != "vong hour^-1" {
		t.Errorf("unit measure = %s", unitString(m.Unit))
	}
	o := f.Decls[9].(*BlockDecl)
	p1 := o.Body.Items[1].(*BlockDecl)
	if p1.Kind != PART || sexpr(p1.Weight) != "70%" || len(p1.Body.Items) != 2 {
		t.Fatalf("part p1 sai")
	}
	use := p1.Body.Items[0].(*UseStmt)
	if sexpr(use.Ref) != "K" || sexpr(use.Weight) != "2" {
		t.Errorf("use sai")
	}
	l := p1.Body.Items[1].(*BlockDecl)
	if l.Kind != KPI || l.Name.Name != "L" || sexpr(l.Weight) != "1" {
		t.Errorf("kpi lồng sai")
	}
	g := f.Decls[6].(*BlockDecl)
	if len(g.Body.Items) != 4 {
		t.Fatalf("grading có %d dòng", len(g.Body.Items))
	}
	if gs := g.Body.Items[2].(*GradeStmt); gs.Op != LSS {
		t.Errorf("grade op = %v", gs.Op)
	}
	if lm := g.Body.Items[3].(*LimitStmt); lm.Grade.Value != "Tốt" || lm.Of.Value != "Đạt" || sexpr(lm.Ratio) != "20%" {
		t.Errorf("limit sai")
	}
	s := f.Decls[5].(*BlockDecl)
	if lv := s.Body.Items[1].(*LevelStmt); !lv.Target || sexpr(lv.Range) != "80%..100%" {
		t.Errorf("level sai")
	}
	tp := f.Decls[10].(*BlockDecl)
	if sexpr(tp.Selector) != `((title in ["CV" "CVC"]) && (unit == "X"))` {
		t.Errorf("selector = %s", sexpr(tp.Selector))
	}
}

func TestSoftKeywordsAsNames(t *testing.T) {
	// unit, grading, scale, org… vẫn dùng làm tên thuộc tính và tên trường
	src := `package p
kpi K {
	formula = tasks.where(unit == "A").count()
	unit = task
	scale = S
}
org O {
	grading = G
	part p 100% { use K }
}
`
	if _, errs := Parse("t", []byte(src)); len(errs) > 0 {
		t.Fatal(errs)
	}
}

func TestParseErrors(t *testing.T) {
	cases := []struct {
		name      string
		src       string
		line, col int
		msg       string
	}{
		{"thiếu package", "kpi K {}\n", 1, 1, "package"},
		{"package không tên", "package\n", 1, 8, "tên"},
		{"import không phải chuỗi", "package p\nimport nd335\n", 2, 8, "ngoặc kép"},
		{"import sau khai báo", "package p\nparam a = 1\nimport \"kpil/nd335\"\n", 3, 1, "import"},
		{"khai báo lạ", "package p\nfoo X {}\n", 2, 1, ""},
		{"kpi thiếu tên", "package p\nkpi {}\n", 2, 5, "tên"},
		{"kpi thiếu {", "package p\nkpi K \"T\"\n", 2, 10, "{"},
		{"kpi chưa đóng", "package p\nkpi K {\n formula = 1\n", 2, 7, "chưa được đóng"},
		{"setting thiếu =", "package p\nkpi K {\n formula 1\n}\n", 3, 10, "="},
		{"setting thiếu giá trị", "package p\nkpi K {\n formula =\n}\n", 3, 11, "bỏ dở"},
		{"hai setting một dòng", "package p\nkpi K {\n a = x b = 2\n}\n", 3, 8, "xuống dòng"},
		{"số rồi tên = đơn vị", "package p\nkpi K {\n a = 1 b = 2\n}\n", 3, 10, "xuống dòng"},
		{"level thiếu khoảng", "package p\nscale S {\n level \"A\"\n}\n", 3, 11, "bỏ dở"},
		{"level khoảng một đầu", "package p\nscale S {\n level \"A\" 1%\n}\n", 3, 14, ".."},
		{"grade thiếu toán tử", "package p\ngrading G {\n \"A\" 90%\n}\n", 3, 6, ">="},
		{"grade toán tử ==", "package p\ngrading G {\n \"A\" == 90%\n}\n", 3, 6, ">="},
		{"limit thiếu of", "package p\ngrading G {\n limit \"A\" <= 20% \"B\"\n}\n", 3, 19, "of"},
		{"part thiếu trọng số", "package p\norg O {\n part p \"P\" {\n }\n}\n", 3, 13, "trọng số"},
		{"template thiếu for", "package p\ntemplate T \"T\" {\n}\n", 2, 16, "for"},
		{"use thiếu tên", "package p\norg O {\n part p 100% {\n use\n }\n}\n", 4, 5, "tên"},
		{"param thiếu =", "package p\nparam a 30%\n", 2, 9, "="},
		{"param khoảng hỏng", "package p\nparam a = 1 in 0..\n", 2, 19, "bỏ dở"},
		{"unit thiếu tên", "package p\nunit\n", 2, 5, "tên"},
		{"unit alias thiếu giá trị", "package p\nunit a =\n", 2, 9, "bỏ dở"},
		{"measure đơn vị hỏng", "package p\nmeasure m (VND/) {}\n", 2, 16, ""},
		{"map dùng =", "package p\nkpi K {\n review = {self = 30%}\n}\n", 3, 17, "':'"},
		{"so sánh dây chuyền", "package p\nkpi K {\n formula = a < b < c\n}\n", 3, 18, "so sánh"},
		{"} thừa", "package p\n}\n", 2, 1, "thừa"},
		{") thừa", "package p\n) ] }\nkpi K {}\n", 2, 1, "thừa"},
		{"chuỗi tiêu đề sai chỗ", "package p\nkpi \"T\" K {}\n", 2, 5, "tên"},
	}
	for _, c := range cases {
		_, errs := Parse("t.kpil", []byte(c.src))
		if len(errs) == 0 {
			t.Errorf("%s: cần lỗi, không có", c.name)
			continue
		}
		e := errs[0]
		if c.line == 0 {
			continue // chỉ cần có lỗi
		}
		if e.Pos.Line != c.line || e.Pos.Col != c.col || !strings.Contains(e.Msg, c.msg) {
			t.Errorf("%s: được [%s] %d:%d %q; muốn %d:%d chứa %q", c.name, e.Code, e.Pos.Line, e.Pos.Col, e.Msg, c.line, c.col, c.msg)
		}
	}
}

func TestParseRecovers(t *testing.T) {
	// lỗi ở khai báo đầu không làm mất các khai báo sau
	src := "package p\nkpi A {\n formula = (1 +\n}\nkpi B {\n formula = 1\n}\nkpi C {\n formula = 2\n}\n"
	f, errs := Parse("t", []byte(src))
	if len(errs) == 0 {
		t.Fatal("cần lỗi")
	}
	var names []string
	for _, d := range f.Decls {
		if b, ok := d.(*BlockDecl); ok && b.Name != nil {
			names = append(names, b.Name.Name)
		}
	}
	if strings.Join(names, ",") != "A,B,C" {
		t.Fatalf("còn lại %v", names)
	}
	if len(errs) > 3 {
		t.Errorf("quá nhiều lỗi dây chuyền: %v", errs)
	}
}

func TestParseManyErrorsBailsOut(t *testing.T) {
	src := "package p\n" + strings.Repeat("kpi {\n", 500)
	_, errs := Parse("t", []byte(src))
	if len(errs) == 0 || len(errs) > maxErrors+5 {
		t.Fatalf("số lỗi = %d", len(errs))
	}
}

// corpus: các tệp .kpil trong repo (packages, examples) — dùng cho round-trip.
func corpus(t *testing.T) map[string][]byte {
	t.Helper()
	m := map[string][]byte{"sample": []byte(sample)}
	for _, pat := range []string{"../../packages/*/*.kpil", "../../examples/*.kpil", "../../examples/*/*.kpil"} {
		files, _ := filepath.Glob(pat)
		for _, p := range files {
			b, err := os.ReadFile(p)
			if err != nil {
				t.Fatal(err)
			}
			m[p] = b
		}
	}
	return m
}

func TestRoundTrip(t *testing.T) {
	for name, src := range corpus(t) {
		f1, errs := Parse(name, src)
		if len(errs) > 0 {
			if strings.Contains(name, "sai") || strings.Contains(name, "errors") {
				continue // ví dụ cố ý sai
			}
			t.Errorf("%s: %v", name, errs)
			continue
		}
		out1 := Format(f1)
		f2, errs := Parse(name, []byte(out1))
		if len(errs) > 0 {
			t.Errorf("%s: in ra rồi đọc lại bị lỗi: %v\n%s", name, errs, out1)
			continue
		}
		out2 := Format(f2)
		if out1 != out2 {
			t.Errorf("%s: Format không ổn định (in → đọc → in khác nhau)", name)
		}
	}
}
