package syntax

import (
	"strings"
	"testing"
)

// FuzzParse: với mọi đầu vào, Parse không được panic hay treo, mọi lỗi phải có mã và vị trí hợp lệ,
// và nếu không lỗi thì in ra rồi đọc lại phải ổn định.
//
//	go test ./syntax -run=^$ -fuzz=FuzzParse -fuzztime=30s
func FuzzParse(f *testing.F) {
	f.Add(sample)
	for _, s := range []string{
		"", "package p", "package p\nkpi K { formula = a + b * c }",
		"package p\nparam a = 30% in 0%..100%",
		"package p\nmeasure m (VND/employee) { from = input }",
		"package p\nscale S { level \"A\" 0%..50% target\n step = 5% }",
		"package p\ngrading G { \"A\" >= 90%\n \"B\" < 90%\n limit \"A\" <= 20% of \"B\" }",
		"package p\norg O { part p 100% { use K weight 2 } }",
		"package p\ntemplate T for title in [\"CV\"] { grading = G }",
		"package p\nkpi K { review = {self: 30%, manager: 70%} }",
		"package p\nkpi K { formula = tasks.where(done && !late).count() / tasks.count() }",
		"package p\nkpi K { formula = (1 +\n}", "{{{{", "))))", "\"", "/*", "5km", "a & b",
	} {
		f.Add(s)
	}
	f.Fuzz(func(t *testing.T, src string) {
		if len(src) > 4096 {
			return
		}
		file, errs := Parse("f.kpil", []byte(src))
		if file == nil {
			t.Fatal("Parse trả nil")
		}
		lines := strings.Count(src, "\n") + 1
		for _, e := range errs {
			if e.Code != "SYN01" && e.Code != "SYN02" {
				t.Fatalf("mã lỗi lạ %s", e.Code)
			}
			if e.Pos.Line < 1 || e.Pos.Line > lines+1 || e.Pos.Col < 1 {
				t.Fatalf("vị trí lỗi sai %v (tệp %d dòng): %s", e.Pos, lines, e.Msg)
			}
			if e.Msg == "" {
				t.Fatal("thông báo rỗng")
			}
		}
		if len(errs) > 0 {
			return
		}
		out := Format(file)
		f2, errs2 := Parse("f.kpil", []byte(out))
		if len(errs2) > 0 {
			t.Fatalf("in ra không đọc lại được: %v\n--- gốc ---\n%s\n--- in ---\n%s", errs2, src, out)
		}
		if out2 := Format(f2); out2 != out {
			t.Fatalf("Format không ổn định\n--- 1 ---\n%s\n--- 2 ---\n%s", out, out2)
		}
	})
}

func FuzzParseExpr(f *testing.F) {
	for _, s := range []string{"a + b * c", "-x", "f(a, b,)", "[1, 2]", "{a: 1}", "30%", "5 (km/hour)", "a < b && c", "x in [\"A\"]", "a.b.c(d)"} {
		f.Add(s)
	}
	f.Fuzz(func(t *testing.T, src string) {
		if len(src) > 1024 {
			return
		}
		x, errs := ParseExpr("e", src)
		if len(errs) > 0 || x == nil {
			return
		}
		s := ExprString(x)
		y, errs := ParseExpr("e", s)
		if len(errs) > 0 {
			t.Fatalf("%q → %q không đọc lại được: %v", src, s, errs)
		}
		if sexpr(x) != sexpr(y) {
			t.Fatalf("%q: cây khác sau khi in lại\n  %s\n  %s", src, sexpr(x), sexpr(y))
		}
	})
}
