//! In cây cú pháp thành mã nguồn chuẩn — tương ứng `syntax/printer.go`.

use super::ast::*;
use super::token::Kind;

/// In cây cú pháp thành mã nguồn chuẩn (thụt lề bằng tab, không giữ chú thích).
/// Dùng để kiểm thử: `parse(format(parse(x)))` phải cho cùng cây.
pub fn format(f: &File) -> String {
    let mut b = String::new();
    if let Some(p) = &f.package {
        b.push_str(&format!("package {}\n", p.name));
    }
    if !f.imports.is_empty() {
        b.push('\n');
        for im in &f.imports {
            match &im.name {
                Some(n) => b.push_str(&format!("import {} {}\n", n.name, quote(&im.path))),
                None => b.push_str(&format!("import {}\n", quote(&im.path))),
            }
        }
    }
    for d in &f.decls {
        b.push('\n');
        write_decl(&mut b, d, 0);
        b.push('\n');
    }
    b
}

fn indent(b: &mut String, n: usize) {
    for _ in 0..n {
        b.push('\t');
    }
}

fn write_decl(b: &mut String, d: &Decl, lvl: usize) {
    indent(b, lvl);
    match d {
        Decl::Unit(x) => {
            b.push_str("unit ");
            for (i, it) in x.items.iter().enumerate() {
                if i > 0 {
                    b.push_str(", ");
                }
                b.push_str(&it.name.name);
                if let Some(t) = &it.title {
                    b.push_str(&format!(" {}", quote(&t.value)));
                }
                if let Some(v) = &it.value {
                    b.push_str(&format!(" = {}", expr_string(v)));
                }
            }
        }
        Decl::Param(x) => {
            b.push_str("param ");
            if let Some(n) = &x.name {
                b.push_str(&n.name);
            }
            if let Some(t) = &x.title {
                b.push_str(&format!(" {}", quote(&t.value)));
            }
            b.push_str(&format!(" = {}", opt_expr_string(x.default.as_ref())));
            if let Some(r) = &x.range {
                b.push_str(&format!(" in {}", range_string(r)));
            }
            if let Some(body) = &x.body {
                write_body(b, Some(body), lvl);
            }
        }
        Decl::Block(x) => write_block_decl(b, x, lvl),
    }
}

fn write_block_decl(b: &mut String, x: &BlockDecl, lvl: usize) {
    b.push_str(x.kind.as_str());
    if let Some(n) = &x.name {
        b.push_str(&format!(" {}", n.name));
    }
    if let Some(t) = &x.title {
        b.push_str(&format!(" {}", quote(&t.value)));
    }
    if let Some(u) = &x.unit {
        b.push_str(&format!(" {}", u.to_text()));
    }
    if let Some(w) = &x.weight {
        if x.kind == Kind::Kpi {
            b.push_str(" weight");
        }
        b.push_str(&format!(" {}", expr_string(w)));
    }
    if let Some(s) = &x.selector {
        b.push_str(&format!(" for {}", expr_string(s)));
    }
    if matches!(x.kind, Kind::Doc | Kind::Subject) && x.body.is_none() {
        return;
    }
    write_body(b, x.body.as_ref(), lvl);
}

fn write_body(b: &mut String, body: Option<&Block>, lvl: usize) {
    b.push_str(" {\n");
    if let Some(body) = body {
        for it in &body.items {
            write_item(b, it, lvl + 1);
        }
    }
    indent(b, lvl);
    b.push('}');
}

fn write_item(b: &mut String, it: &Item, lvl: usize) {
    indent(b, lvl);
    match it {
        Item::Block(x) => write_block_decl(b, x, lvl),
        Item::Setting(x) => b.push_str(&format!("{} = {}", x.name.name, expr_string(&x.value))),
        Item::Use(x) => {
            b.push_str(&format!("use {}", expr_string(&x.reference)));
            if let Some(w) = &x.weight {
                b.push_str(&format!(" weight {}", expr_string(w)));
            }
        }
        Item::Level(x) => {
            b.push_str(&format!("level {} {}", quote(&x.title.value), range_string(&x.range)));
            if x.target {
                b.push_str(" target");
            }
        }
        Item::Grade(x) => b.push_str(&format!("{} {} {}", quote(&x.title.value), x.op, expr_string(&x.value))),
        Item::Limit(x) => b.push_str(&format!(
            "limit {} <= {} of {}",
            quote(&x.grade.value),
            expr_string(&x.ratio),
            quote(&x.of.value)
        )),
    }
    b.push('\n');
}

fn opt_expr_string(e: Option<&Expr>) -> String {
    e.map(expr_string).unwrap_or_default()
}

fn range_string(r: &RangeExpr) -> String {
    format!("{}..{}", expr_string(&r.lo), expr_string(&r.hi))
}

/// In một biểu thức (dạng chuẩn, giữ nguyên ngoặc của người viết) — `ExprString` của Go.
pub fn expr_string(e: &Expr) -> String {
    match e {
        Expr::Ident(x) => x.name.clone(),
        Expr::Number(x) => {
            let mut s = x.raw.clone();
            if let Some(u) = &x.unit {
                if u.terms.len() == 1 && u.terms[0].pow == 1 {
                    s += &format!(" {}", u.to_text());
                } else {
                    s += &format!(" ({})", u.to_text());
                }
            }
            s
        }
        Expr::Str(x) => quote(&x.value),
        Expr::Bool(x) => if x.value { "true" } else { "false" }.to_string(),
        Expr::List(x) => format!("[{}]", x.elems.iter().map(expr_string).collect::<Vec<_>>().join(", ")),
        Expr::Map(x) => format!(
            "{{{}}}",
            x.entries.iter().map(|en| format!("{}: {}", en.key.name, expr_string(&en.value))).collect::<Vec<_>>().join(", ")
        ),
        Expr::Unary(x) => format!("{}{}", x.op, expr_string(&x.x)),
        Expr::Binary(x) => format!("{} {} {}", expr_string(&x.x), x.op, expr_string(&x.y)),
        Expr::Call(x) => format!("{}({})", expr_string(&x.fun), x.args.iter().map(expr_string).collect::<Vec<_>>().join(", ")),
        Expr::Selector(x) => format!("{}.{}", expr_string(&x.x), x.sel.name),
        Expr::Paren(x) => format!("({})", expr_string(&x.x)),
        Expr::Range(x) => range_string(x),
    }
}

/// Viết chuỗi theo cú pháp KPIL: chỉ thoát \n \t \\ \", giữ nguyên chữ Unicode.
pub fn quote(s: &str) -> String {
    let mut b = String::from("\"");
    for r in s.chars() {
        match r {
            '\n' => b.push_str("\\n"),
            '\t' => b.push_str("\\t"),
            '\\' => b.push_str("\\\\"),
            '"' => b.push_str("\\\""),
            _ => b.push(r),
        }
    }
    b.push('"');
    b
}
