package syntax

import (
	"strings"
	"testing"
)

// toks trả chuỗi mô tả gọn các từ tố: Kind hoặc Kind(lit), ngăn bởi dấu cách; ASI viết là ';'.
func toks(t *testing.T, src string) (string, []*Error) {
	t.Helper()
	ts, errs := Tokenize("t.kpil", []byte(src))
	var b []string
	for _, k := range ts {
		switch k.Kind {
		case EOF:
			continue
		case SEMI:
			b = append(b, ";")
		case IDENT:
			b = append(b, "IDENT("+k.Lit+")")
		case NUMBER:
			b = append(b, "NUMBER("+k.Lit+")")
		case PERCENT:
			b = append(b, "PERCENT("+k.Lit+"%)")
		case STRING:
			b = append(b, "STRING("+k.Lit+")")
		default:
			b = append(b, k.Kind.String())
		}
	}
	return strings.Join(b, " "), errs
}

func TestLexerTokens(t *testing.T) {
	cases := []struct{ src, want string }{
		{`abc`, `IDENT(abc) ;`},
		{`tỷLệ_2`, `IDENT(tỷLệ_2) ;`},
		{`12`, `NUMBER(12) ;`},
		{`1.5`, `NUMBER(1.5) ;`},
		{`1_000_000`, `NUMBER(1000000) ;`},
		{`1e9`, `NUMBER(1e9) ;`},
		{`2.5e-3`, `NUMBER(2.5e-3) ;`},
		{`30%`, `PERCENT(30%) ;`},
		{`0.5%`, `PERCENT(0.5%) ;`},
		{`"xin chào"`, `STRING(xin chào) ;`},
		{`"a\"b"`, `STRING(a"b) ;`},
		{`"a\\b\n"`, "STRING(a\\b\n) ;"},
		{`a + b - c * d / e`, `IDENT(a) + IDENT(b) - IDENT(c) * IDENT(d) / IDENT(e) ;`},
		{`a && b || !c`, `IDENT(a) && IDENT(b) || ! IDENT(c) ;`},
		{`a == b != c < d <= e > f >= g`, `IDENT(a) == IDENT(b) != IDENT(c) < IDENT(d) <= IDENT(e) > IDENT(f) >= IDENT(g) ;`},
		{`0%..65%`, `PERCENT(0%) .. PERCENT(65%) ;`},
		{`1..2`, `NUMBER(1) .. NUMBER(2) ;`},
		{`x.y`, `IDENT(x) . IDENT(y) ;`},
		{`m^2`, `IDENT(m) ^ NUMBER(2) ;`},
		{`f(a, b)`, `IDENT(f) ( IDENT(a) , IDENT(b) ) ;`},
		{`[1, 2]`, `[ NUMBER(1) , NUMBER(2) ] ;`},
		{`{a: 1}`, `{ IDENT(a) : NUMBER(1) } ;`},
		{`x = 1`, `IDENT(x) = NUMBER(1) ;`},
		{`true false`, `true false ;`},
		{`package import for in`, `package import for in`},
		// từ khoá mềm vẫn là IDENT ở tầng từ vựng
		{`kpi measure unit param`, `IDENT(kpi) IDENT(measure) IDENT(unit) IDENT(param) ;`},
		// chú thích
		{"a // chú thích\nb", `IDENT(a) ; IDENT(b) ;`},
		{"a /* chú\nthích */ b", `IDENT(a) ; IDENT(b) ;`},
		{"a /* cùng dòng */ b", `IDENT(a) IDENT(b) ;`},
		// ASI: chỉ chèn sau từ tố có thể kết thúc câu
		{"a +\nb", `IDENT(a) + IDENT(b) ;`},
		{"f(\na,\nb,\n)", `IDENT(f) ( IDENT(a) ; , IDENT(b) ; , ) ;`[:0] + `IDENT(f) ( IDENT(a) , IDENT(b) , ) ;`},
		{"x)\n", `IDENT(x) ) ;`},
		{"x]\n", `IDENT(x) ] ;`},
		{"}\n", `} ;`},
		{"\"s\"\n", `STRING(s) ;`},
		{"true\n", `true ;`},
		{"30%\n", `PERCENT(30%) ;`},
		{"{\n", `{`},
		{"=\n", `=`},
		{"\n\n\n", ``},
		{"a\n\n\nb", `IDENT(a) ; IDENT(b) ;`},
	}
	for _, c := range cases {
		got, errs := toks(t, c.src)
		if len(errs) > 0 {
			t.Errorf("%q: lỗi không mong đợi: %v", c.src, errs)
			continue
		}
		if got != c.want {
			t.Errorf("%q:\n  được  %s\n  muốn  %s", c.src, got, c.want)
		}
	}
}

func TestLexerASIAcrossLines(t *testing.T) {
	// danh sách nhiều dòng có dấu phẩy cuối: ASI sau phần tử cuối vẫn hợp lệ cho parser
	src := "x = [\n  1,\n  2,\n]\n"
	got, errs := toks(t, src)
	if len(errs) > 0 {
		t.Fatal(errs)
	}
	want := `IDENT(x) = [ NUMBER(1) , NUMBER(2) , ] ;`
	if got != want {
		t.Fatalf("được %s\nmuốn %s", got, want)
	}
}

func TestLexerPositions(t *testing.T) {
	src := "ab cd\n  \"é\" 30%\n"
	ts, errs := Tokenize("p.kpil", []byte(src))
	if len(errs) > 0 {
		t.Fatal(errs)
	}
	want := []struct {
		k         Kind
		line, col int
	}{{IDENT, 1, 1}, {IDENT, 1, 4}, {SEMI, 1, 6}, {STRING, 2, 3}, {PERCENT, 2, 7}, {SEMI, 2, 10}, {EOF, 3, 1}}
	if len(ts) != len(want) {
		t.Fatalf("số từ tố %d, muốn %d: %v", len(ts), len(want), ts)
	}
	for i, w := range want {
		if ts[i].Kind != w.k || ts[i].Pos.Line != w.line || ts[i].Pos.Col != w.col {
			t.Errorf("từ tố %d: được %v@%d:%d, muốn %v@%d:%d", i, ts[i].Kind, ts[i].Pos.Line, ts[i].Pos.Col, w.k, w.line, w.col)
		}
	}
	if ts[0].Pos.File != "p.kpil" {
		t.Errorf("Pos.File = %q", ts[0].Pos.File)
	}
}

func TestLexerErrors(t *testing.T) {
	cases := []struct {
		src       string
		line, col int
		msg       string // một mẩu của thông báo
	}{
		{`5km`, 1, 2, "cách"},
		{`5e`, 1, 2, "mũ"},
		{`5ekm`, 1, 2, "cách"},
		{`a & b`, 1, 3, "&&"},
		{`a | b`, 1, 3, "||"},
		{`a % b`, 1, 3, "%"},
		{`a × b`, 1, 3, "*"},
		{`a ÷ b`, 1, 3, "/"},
		{`“abc”`, 1, 1, "nháy thẳng"},
		{`"abc`, 1, 1, "chưa được đóng"},
		{"\"ab\ncd\"", 1, 1, "chưa được đóng"},
		{`"a\qb"`, 1, 3, "\\q"},
		{`1e`, 1, 2, "mũ"},
		{`1e+`, 1, 2, "mũ"},
		{`1__0`, 1, 2, "_"},
		{`1_`, 1, 2, "_"},
		{`@`, 1, 1, "@"},
		{"x /* mở", 1, 3, "*/"},
	}
	for _, c := range cases {
		_, errs := Tokenize("t.kpil", []byte(c.src))
		if len(errs) == 0 {
			t.Errorf("%q: cần lỗi SYN01, không có", c.src)
			continue
		}
		e := errs[0]
		if e.Code != "SYN01" {
			t.Errorf("%q: mã %s, muốn SYN01", c.src, e.Code)
		}
		if e.Pos.Line != c.line || e.Pos.Col != c.col {
			t.Errorf("%q: vị trí %d:%d, muốn %d:%d (%s)", c.src, e.Pos.Line, e.Pos.Col, c.line, c.col, e.Msg)
		}
		if !strings.Contains(e.Msg, c.msg) {
			t.Errorf("%q: thông báo %q không chứa %q", c.src, e.Msg, c.msg)
		}
	}
}

func TestLexerNeverPanics(t *testing.T) {
	for _, s := range []string{"", "\x00", "\xff\xfe", "\"\\", "/*", "/", "1e+", "..", "...", "%%", "1%%", "\r\n\r\n", "\t", strings.Repeat("(", 1000)} {
		Tokenize("t", []byte(s))
	}
}
