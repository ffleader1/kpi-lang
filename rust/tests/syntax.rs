//! Test riêng cho bộ tách từ, bộ phân tích và bộ in — tương ứng `syntax/*_test.go`.

use kpil::syntax::*;

// ───────────────────────── lexer ─────────────────────────

fn toks(src: &str) -> (String, Vec<Error>) {
    let (ts, errs) = tokenize("t.kpil", src.as_bytes());
    let mut b = Vec::new();
    for k in ts {
        match k.kind {
            Kind::Eof => continue,
            Kind::Semi => b.push(";".to_string()),
            Kind::Ident => b.push(format!("IDENT({})", k.lit)),
            Kind::Number => b.push(format!("NUMBER({})", k.lit)),
            Kind::Percent => b.push(format!("PERCENT({}%)", k.lit)),
            Kind::String => b.push(format!("STRING({})", k.lit)),
            _ => b.push(k.kind.to_string()),
        }
    }
    (b.join(" "), errs)
}

#[test]
fn lexer_tokens() {
    let cases: &[(&str, &str)] = &[
        ("abc", "IDENT(abc) ;"),
        ("tỷLệ_2", "IDENT(tỷLệ_2) ;"),
        ("12", "NUMBER(12) ;"),
        ("1.5", "NUMBER(1.5) ;"),
        ("1_000_000", "NUMBER(1000000) ;"),
        ("1e9", "NUMBER(1e9) ;"),
        ("2.5e-3", "NUMBER(2.5e-3) ;"),
        ("30%", "PERCENT(30%) ;"),
        ("0.5%", "PERCENT(0.5%) ;"),
        ("\"xin chào\"", "STRING(xin chào) ;"),
        (r#""a\"b""#, "STRING(a\"b) ;"),
        (r#""a\\b\n""#, "STRING(a\\b\n) ;"),
        ("a + b - c * d / e", "IDENT(a) + IDENT(b) - IDENT(c) * IDENT(d) / IDENT(e) ;"),
        ("a && b || !c", "IDENT(a) && IDENT(b) || ! IDENT(c) ;"),
        ("a == b != c < d <= e > f >= g", "IDENT(a) == IDENT(b) != IDENT(c) < IDENT(d) <= IDENT(e) > IDENT(f) >= IDENT(g) ;"),
        ("0%..65%", "PERCENT(0%) .. PERCENT(65%) ;"),
        ("1..2", "NUMBER(1) .. NUMBER(2) ;"),
        ("x.y", "IDENT(x) . IDENT(y) ;"),
        ("m^2", "IDENT(m) ^ NUMBER(2) ;"),
        ("f(a, b)", "IDENT(f) ( IDENT(a) , IDENT(b) ) ;"),
        ("[1, 2]", "[ NUMBER(1) , NUMBER(2) ] ;"),
        ("{a: 1}", "{ IDENT(a) : NUMBER(1) } ;"),
        ("x = 1", "IDENT(x) = NUMBER(1) ;"),
        ("true false", "true false ;"),
        ("package import for in", "package import for in"),
        ("kpi measure unit param", "IDENT(kpi) IDENT(measure) IDENT(unit) IDENT(param) ;"),
        ("a // chú thích\nb", "IDENT(a) ; IDENT(b) ;"),
        ("a /* chú\nthích */ b", "IDENT(a) ; IDENT(b) ;"),
        ("a /* cùng dòng */ b", "IDENT(a) IDENT(b) ;"),
        ("a +\nb", "IDENT(a) + IDENT(b) ;"),
        ("f(\na,\nb,\n)", "IDENT(f) ( IDENT(a) , IDENT(b) , ) ;"),
        ("x)\n", "IDENT(x) ) ;"),
        ("x]\n", "IDENT(x) ] ;"),
        ("}\n", "} ;"),
        ("\"s\"\n", "STRING(s) ;"),
        ("true\n", "true ;"),
        ("30%\n", "PERCENT(30%) ;"),
        ("{\n", "{"),
        ("=\n", "="),
        ("\n\n\n", ""),
        ("a\n\n\nb", "IDENT(a) ; IDENT(b) ;"),
    ];
    for (src, want) in cases {
        let (got, errs) = toks(src);
        assert!(errs.is_empty(), "{:?}: lỗi không mong đợi: {:?}", src, errs);
        assert_eq!(&got, want, "{:?}", src);
    }
}

#[test]
fn lexer_asi_across_lines() {
    let (got, errs) = toks("x = [\n  1,\n  2,\n]\n");
    assert!(errs.is_empty());
    assert_eq!(got, "IDENT(x) = [ NUMBER(1) , NUMBER(2) , ] ;");
}

#[test]
fn lexer_positions() {
    let (ts, errs) = tokenize("p.kpil", "ab cd\n  \"é\" 30%\n".as_bytes());
    assert!(errs.is_empty());
    let want = [
        (Kind::Ident, 1, 1),
        (Kind::Ident, 1, 4),
        (Kind::Semi, 1, 6),
        (Kind::String, 2, 3),
        (Kind::Percent, 2, 7),
        (Kind::Semi, 2, 10),
        (Kind::Eof, 3, 1),
    ];
    assert_eq!(ts.len(), want.len());
    for (t, w) in ts.iter().zip(want.iter()) {
        assert_eq!((t.kind, t.pos.line, t.pos.col), *w);
    }
    assert_eq!(ts[0].pos.file, "p.kpil");
}

#[test]
fn lexer_errors() {
    let cases: &[(&str, usize, usize, &str)] = &[
        ("5km", 1, 2, "cách"),
        ("5e", 1, 2, "mũ"),
        ("5ekm", 1, 2, "cách"),
        ("a & b", 1, 3, "&&"),
        ("a | b", 1, 3, "||"),
        ("a % b", 1, 3, "%"),
        ("a × b", 1, 3, "*"),
        ("a ÷ b", 1, 3, "/"),
        ("“abc”", 1, 1, "nháy thẳng"),
        ("\"abc", 1, 1, "chưa được đóng"),
        ("\"ab\ncd\"", 1, 1, "chưa được đóng"),
        (r#""a\qb""#, 1, 3, "\\q"),
        ("1e", 1, 2, "mũ"),
        ("1e+", 1, 2, "mũ"),
        ("1__0", 1, 2, "_"),
        ("1_", 1, 2, "_"),
        ("@", 1, 1, "@"),
        ("x /* mở", 1, 3, "*/"),
    ];
    for (src, line, col, msg) in cases {
        let (_, errs) = tokenize("t.kpil", src.as_bytes());
        assert!(!errs.is_empty(), "{:?}: cần lỗi SYN01", src);
        let e = &errs[0];
        assert_eq!(e.code, "SYN01", "{:?}", src);
        assert_eq!((e.pos.line, e.pos.col), (*line, *col), "{:?}: {}", src, e.msg);
        assert!(e.msg.contains(msg), "{:?}: {:?} không chứa {:?}", src, e.msg, msg);
    }
}

#[test]
fn lexer_never_panics() {
    let long = "(".repeat(1000);
    let inputs: Vec<&[u8]> = vec![
        b"", b"\x00", b"\xff\xfe", b"\"\\", b"/*", b"/", b"1e+", b"..", b"...", b"%%", b"1%%", b"\r\n\r\n", b"\t", long.as_bytes(),
        b"\xed\xa0\x80", b"\xe2\x80", b"\"\xff\"", b"a\xc0b",
    ];
    for s in inputs {
        tokenize("t", s);
    }
}

#[test]
fn lexer_invalid_utf8_reports_twice_like_go() {
    let (_, errs) = tokenize("t", b"a \xff");
    // Go: next() báo hai lỗi cho mỗi byte lạ, rồi "ký tự không hợp lệ '�'"
    assert_eq!(errs.len(), 3, "{:?}", errs);
    assert!(errs.iter().all(|e| e.pos.col == 3));
}

// ───────────────────────── parser ─────────────────────────

fn unit_string(u: &UnitExpr) -> String {
    u.terms
        .iter()
        .map(|t| if t.pow != 1 { format!("{}^{}", t.name, t.pow) } else { t.name.clone() })
        .collect::<Vec<_>>()
        .join(" ")
}

/// In cây biểu thức dạng đầy đủ ngoặc để kiểm tra độ ưu tiên và tính kết hợp.
fn sexpr(e: &Expr) -> String {
    match e {
        Expr::Ident(x) => x.name.clone(),
        Expr::Number(x) => {
            let mut s = x.raw.clone();
            if let Some(u) = &x.unit {
                s += &format!("[{}]", unit_string(u));
            }
            s
        }
        Expr::Str(x) => format!("\"{}\"", x.value),
        Expr::Bool(x) => x.value.to_string(),
        Expr::List(x) => format!("[{}]", x.elems.iter().map(sexpr).collect::<Vec<_>>().join(" ")),
        Expr::Map(x) => format!(
            "{{{}}}",
            x.entries.iter().map(|e| format!("{}:{}", e.key.name, sexpr(&e.value))).collect::<Vec<_>>().join(" ")
        ),
        Expr::Unary(x) => format!("({}{})", x.op, sexpr(&x.x)),
        Expr::Binary(x) => format!("({} {} {})", sexpr(&x.x), x.op, sexpr(&x.y)),
        Expr::Call(x) => format!("{}({})", sexpr(&x.fun), x.args.iter().map(sexpr).collect::<Vec<_>>().join(" ")),
        Expr::Selector(x) => format!("{}.{}", sexpr(&x.x), x.sel.name),
        Expr::Paren(x) => sexpr(&x.x),
        Expr::Range(x) => format!("{}..{}", sexpr(&x.lo), sexpr(&x.hi)),
    }
}

#[test]
fn expr_precedence() {
    let cases: &[(&str, &str)] = &[
        ("a + b * c", "(a + (b * c))"),
        ("(a + b) * c", "((a + b) * c)"),
        ("a - b - c", "((a - b) - c)"),
        ("a / b / c", "((a / b) / c)"),
        ("a * b / c * d", "(((a * b) / c) * d)"),
        ("-a * b", "((-a) * b)"),
        ("- - a", "(-(-a))"),
        ("!a && b", "((!a) && b)"),
        ("a || b && c", "(a || (b && c))"),
        ("a && b || c && d", "((a && b) || (c && d))"),
        ("a < b && c >= d", "((a < b) && (c >= d))"),
        ("a + 1 < b * 2", "((a + 1) < (b * 2))"),
        ("a == b || c != d", "((a == b) || (c != d))"),
        ("title in [\"TP\", \"PTP\"] && unit == \"X\"", "((title in [\"TP\" \"PTP\"]) && (unit == \"X\"))"),
        ("!done", "(!done)"),
        ("tasks.where(done && onTime).count()", "tasks.where((done && onTime)).count()"),
        ("tasks.where(isOwner).sum(weight) / tasks.count()", "(tasks.where(isOwner).sum(weight) / tasks.count())"),
        ("nd335.SoLuong", "nd335.SoLuong"),
        ("min(a, b, c)", "min(a b c)"),
        ("f()", "f()"),
        ("f(a)(b)", "f(a)(b)"),
        ("max(0, 1 - 25% * errors)", "max(0 (1 - (25% * errors)))"),
        ("30%", "30%"),
        ("48 hour", "48[hour]"),
        ("1.5 km", "1.5[km]"),
        ("80000 (VND/employee)", "80000[VND employee^-1]"),
        ("5 (m^2)", "5[m^2]"),
        ("5 (kWh/m^2)", "5[kWh m^-2]"),
        ("5 km / 1 hour", "(5[km] / 1[hour])"),
        ("2 * 3 km", "(2 * 3[km])"),
        ("[1, 2, 3,]", "[1 2 3]"),
        ("[]", "[]"),
        ("{self: 30%, manager: 70%}", "{self:30% manager:70%}"),
        ("{}", "{}"),
        ("\"chuỗi\"", "\"chuỗi\""),
        ("true && false", "(true && false)"),
        ("tag(\"NQ57\") || key", "(tag(\"NQ57\") || key)"),
        ("a + b", "(a + b)"),
    ];
    for (src, want) in cases {
        let (x, errs) = parse_expr("e", src);
        assert!(errs.is_empty(), "{:?}: {:?}", src, errs);
        assert_eq!(&sexpr(&x), want, "{:?}", src);
    }
}

#[test]
fn expr_multiline() {
    for s in ["f(\n a,\n b,\n)", "[\n 1,\n 2,\n]", "{\n self: 30%,\n manager: 70%,\n}", "tasks.where(\n done && onTime,\n).count()"] {
        let (_, errs) = parse_expr("e", s);
        assert!(errs.is_empty(), "{:?}: {:?}", s, errs);
    }
}

#[test]
fn expr_errors() {
    let cases: &[(&str, &str, usize, usize, &str)] = &[
        ("a +", "SYN02", 1, 4, "biểu thức"),
        ("a < b < c", "SYN02", 1, 7, "so sánh"),
        ("a == b == c", "SYN02", 1, 8, "so sánh"),
        ("(a + b", "SYN02", 1, 7, ")"),
        ("f(a b)", "SYN02", 1, 5, ""),
        ("{self = 30%}", "SYN02", 1, 7, ":"),
        ("{1: 2}", "SYN02", 1, 2, "tên"),
        ("[1, 2", "SYN02", 1, 6, "]"),
        ("[1,\n 2\n", "SYN02", 2, 3, "]"),
        ("a b", "SYN02", 1, 3, "thừa"),
        ("*a", "SYN02", 1, 1, ""),
        ("1.", "SYN02", 1, 3, "tên"),
        ("a.", "SYN02", 1, 3, ""),
        ("a.1", "SYN02", 1, 2, "thừa"),
        ("5 (VND/", "SYN02", 1, 8, ""),
    ];
    for (src, code, line, col, msg) in cases {
        let (_, errs) = parse_expr("e", src);
        assert!(!errs.is_empty(), "{:?}: cần lỗi", src);
        let e = &errs[0];
        assert!(
            e.code == *code && e.pos.line == *line && e.pos.col == *col && e.msg.contains(msg),
            "{:?}: được [{}] {}:{} {:?}; muốn [{}] {}:{} chứa {:?}",
            src,
            e.code,
            e.pos.line,
            e.pos.col,
            e.msg,
            code,
            line,
            col,
            msg
        );
    }
}

pub const SAMPLE: &str = r#"// tệp mẫu đủ mọi loại khai báo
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
"#;

#[test]
fn parse_sample() {
    let (f, errs) = parse("mau.kpil", SAMPLE.as_bytes());
    assert!(errs.is_empty(), "{:?}", errs);
    assert_eq!(f.package.as_ref().unwrap().name, "mau");
    assert_eq!(f.imports.len(), 2);
    assert_eq!(f.imports[0].path, "kpil/nd335");
    assert_eq!(f.imports[1].name.as_ref().unwrap().name, "n");
    let kinds: Vec<String> = f
        .decls
        .iter()
        .map(|d| match d {
            Decl::Unit(_) => "unit".to_string(),
            Decl::Param(x) => format!("param:{}", x.name.as_ref().unwrap().name),
            Decl::Block(x) => match &x.name {
                Some(n) => format!("{}:{}", x.kind, n.name),
                None => x.kind.to_string(),
            },
        })
        .collect();
    assert_eq!(kinds.join(" "), "unit unit param:a param:b policy scale:S grading:G measure:m kpi:K org:O template:T");
    let Decl::Param(pa) = &f.decls[2] else { panic!() };
    assert_eq!(pa.title.as_ref().unwrap().value, "Tham số a");
    assert!(pa.range.is_some());
    assert_eq!(sexpr(pa.default.as_ref().unwrap()), "30%");
    let Decl::Unit(u) = &f.decls[1] else { panic!() };
    assert_eq!(u.items.len(), 1);
    assert_eq!(u.items[0].name.name, "trieuDong");
    assert_eq!(sexpr(u.items[0].value.as_ref().unwrap()), "1000000[VND]");
    let Decl::Block(m) = &f.decls[7] else { panic!() };
    assert_eq!(unit_string(m.unit.as_ref().unwrap()), "vong hour^-1");
    let Decl::Block(o) = &f.decls[9] else { panic!() };
    let Item::Block(p1) = &o.body.as_ref().unwrap().items[1] else { panic!() };
    assert_eq!(p1.kind, Kind::Part);
    assert_eq!(sexpr(p1.weight.as_ref().unwrap()), "70%");
    let items = &p1.body.as_ref().unwrap().items;
    assert_eq!(items.len(), 2);
    let Item::Use(us) = &items[0] else { panic!() };
    assert_eq!(sexpr(&us.reference), "K");
    assert_eq!(sexpr(us.weight.as_ref().unwrap()), "2");
    let Item::Block(l) = &items[1] else { panic!() };
    assert_eq!((l.kind, l.name.as_ref().unwrap().name.as_str()), (Kind::Kpi, "L"));
    assert_eq!(sexpr(l.weight.as_ref().unwrap()), "1");
    let Decl::Block(g) = &f.decls[6] else { panic!() };
    let gi = &g.body.as_ref().unwrap().items;
    assert_eq!(gi.len(), 4);
    let Item::Grade(gs) = &gi[2] else { panic!() };
    assert_eq!(gs.op, Kind::Lss);
    let Item::Limit(lm) = &gi[3] else { panic!() };
    assert_eq!((lm.grade.value.as_str(), lm.of.value.as_str(), sexpr(&lm.ratio)), ("Tốt", "Đạt", "20%".to_string()));
    let Decl::Block(s) = &f.decls[5] else { panic!() };
    let Item::Level(lv) = &s.body.as_ref().unwrap().items[1] else { panic!() };
    assert!(lv.target);
    assert_eq!(format!("{}..{}", sexpr(&lv.range.lo), sexpr(&lv.range.hi)), "80%..100%");
    let Decl::Block(tp) = &f.decls[10] else { panic!() };
    assert_eq!(sexpr(tp.selector.as_ref().unwrap()), "((title in [\"CV\" \"CVC\"]) && (unit == \"X\"))");
}

#[test]
fn soft_keywords_as_names() {
    let src = "package p\nkpi K {\n\tformula = tasks.where(unit == \"A\").count()\n\tunit = task\n\tscale = S\n}\norg O {\n\tgrading = G\n\tpart p 100% { use K }\n}\n";
    let (_, errs) = parse("t", src.as_bytes());
    assert!(errs.is_empty(), "{:?}", errs);
}

#[test]
fn parse_errors() {
    let cases: &[(&str, &str, usize, usize, &str)] = &[
        ("thiếu package", "kpi K {}\n", 1, 1, "package"),
        ("package không tên", "package\n", 1, 8, "tên"),
        ("import không phải chuỗi", "package p\nimport nd335\n", 2, 8, "ngoặc kép"),
        ("import sau khai báo", "package p\nparam a = 1\nimport \"kpil/nd335\"\n", 3, 1, "import"),
        ("khai báo lạ", "package p\nfoo X {}\n", 2, 1, ""),
        ("kpi thiếu tên", "package p\nkpi {}\n", 2, 5, "tên"),
        ("kpi thiếu {", "package p\nkpi K \"T\"\n", 2, 10, "{"),
        ("kpi chưa đóng", "package p\nkpi K {\n formula = 1\n", 2, 7, "chưa được đóng"),
        ("setting thiếu =", "package p\nkpi K {\n formula 1\n}\n", 3, 10, "="),
        ("setting thiếu giá trị", "package p\nkpi K {\n formula =\n}\n", 3, 11, "bỏ dở"),
        ("hai setting một dòng", "package p\nkpi K {\n a = x b = 2\n}\n", 3, 8, "xuống dòng"),
        ("số rồi tên = đơn vị", "package p\nkpi K {\n a = 1 b = 2\n}\n", 3, 10, "xuống dòng"),
        ("level thiếu khoảng", "package p\nscale S {\n level \"A\"\n}\n", 3, 11, "bỏ dở"),
        ("level khoảng một đầu", "package p\nscale S {\n level \"A\" 1%\n}\n", 3, 14, ".."),
        ("grade thiếu toán tử", "package p\ngrading G {\n \"A\" 90%\n}\n", 3, 6, ">="),
        ("grade toán tử ==", "package p\ngrading G {\n \"A\" == 90%\n}\n", 3, 6, ">="),
        ("limit thiếu of", "package p\ngrading G {\n limit \"A\" <= 20% \"B\"\n}\n", 3, 19, "of"),
        ("part thiếu trọng số", "package p\norg O {\n part p \"P\" {\n }\n}\n", 3, 13, "trọng số"),
        ("template thiếu for", "package p\ntemplate T \"T\" {\n}\n", 2, 16, "for"),
        ("use thiếu tên", "package p\norg O {\n part p 100% {\n use\n }\n}\n", 4, 5, "tên"),
        ("param thiếu =", "package p\nparam a 30%\n", 2, 9, "="),
        ("param khoảng hỏng", "package p\nparam a = 1 in 0..\n", 2, 19, "bỏ dở"),
        ("unit thiếu tên", "package p\nunit\n", 2, 5, "tên"),
        ("unit alias thiếu giá trị", "package p\nunit a =\n", 2, 9, "bỏ dở"),
        ("measure đơn vị hỏng", "package p\nmeasure m (VND/) {}\n", 2, 16, ""),
        ("map dùng =", "package p\nkpi K {\n review = {self = 30%}\n}\n", 3, 17, "':'"),
        ("so sánh dây chuyền", "package p\nkpi K {\n formula = a < b < c\n}\n", 3, 18, "so sánh"),
        ("} thừa", "package p\n}\n", 2, 1, "thừa"),
        (") thừa", "package p\n) ] }\nkpi K {}\n", 2, 1, "thừa"),
        ("chuỗi tiêu đề sai chỗ", "package p\nkpi \"T\" K {}\n", 2, 5, "tên"),
    ];
    for (name, src, line, col, msg) in cases {
        let (_, errs) = parse("t.kpil", src.as_bytes());
        assert!(!errs.is_empty(), "{}: cần lỗi", name);
        let e = &errs[0];
        assert!(
            e.pos.line == *line && e.pos.col == *col && e.msg.contains(msg),
            "{}: được [{}] {}:{} {:?}; muốn {}:{} chứa {:?}",
            name,
            e.code,
            e.pos.line,
            e.pos.col,
            e.msg,
            line,
            col,
            msg
        );
    }
}

#[test]
fn parse_recovers() {
    let src = "package p\nkpi A {\n formula = (1 +\n}\nkpi B {\n formula = 1\n}\nkpi C {\n formula = 2\n}\n";
    let (f, errs) = parse("t", src.as_bytes());
    assert!(!errs.is_empty());
    let names: Vec<String> = f
        .decls
        .iter()
        .filter_map(|d| match d {
            Decl::Block(b) => b.name.as_ref().map(|n| n.name.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(names.join(","), "A,B,C");
    assert!(errs.len() <= 3, "quá nhiều lỗi dây chuyền: {:?}", errs);
}

#[test]
fn parse_many_errors_bails_out() {
    let src = format!("package p\n{}", "kpi {\n".repeat(500));
    let (_, errs) = parse("t", src.as_bytes());
    assert!(!errs.is_empty() && errs.len() <= 55, "số lỗi = {}", errs.len());
}

fn corpus() -> Vec<(String, Vec<u8>)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut out = vec![("sample".to_string(), SAMPLE.as_bytes().to_vec())];
    let mut dirs = vec![root.join("packages"), root.join("examples")];
    while let Some(d) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().map(|x| x == "kpil").unwrap_or(false) {
                out.push((p.display().to_string(), std::fs::read(&p).unwrap()));
            }
        }
    }
    out
}

#[test]
fn round_trip() {
    let c = corpus();
    assert!(c.len() >= 5, "thiếu tệp mẫu: {}", c.len());
    for (name, src) in c {
        let (f1, errs) = parse(&name, &src);
        if !errs.is_empty() {
            assert!(name.contains("sai") || name.contains("errors"), "{}: {:?}", name, errs);
            continue;
        }
        let out1 = format(&f1);
        let (f2, errs) = parse(&name, out1.as_bytes());
        assert!(errs.is_empty(), "{}: in ra rồi đọc lại bị lỗi: {:?}\n{}", name, errs, out1);
        assert_eq!(out1, format(&f2), "{}: Format không ổn định", name);
    }
}

#[test]
fn deep_nesting_is_an_error_not_a_crash() {
    let src = format!("package p\nparam a = {}1{}\n", "(".repeat(5000), ")".repeat(5000));
    let (_, errs) = parse("t", src.as_bytes());
    assert!(errs.iter().any(|e| e.msg.contains("lồng quá sâu")), "{:?}", errs.first());
    let (_, errs) = parse_expr("e", &"-".repeat(5000));
    assert!(!errs.is_empty());
}
