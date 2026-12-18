//! Công thức viết bằng lời thường — tương ứng `words.go`.

use crate::program::{DeclRef, Package};
use crate::syntax::{expr_string, CallExpr, Expr, Kind};

/// Viết một công thức bằng lời thường (tiếng Việt), vd
/// `tasks.where(done && onTime).count() / tasks.where(!cancelled).count()`
/// → "số việc [đã xong và xong đúng hạn] / số việc [chưa huỷ]".
/// Tên measure, param, kpi được thay bằng tiêu đề (nếu có). Giống hệt bản Go.
pub fn words(pkg: &Package, e: &Expr) -> String {
    W { pkg }.expr(e, false)
}

struct W<'a> {
    pkg: &'a Package,
}

fn field_words(n: &str) -> Option<&'static str> {
    Some(match n {
        "done" => "đã xong",
        "open" => "còn mở",
        "cancelled" => "đã huỷ",
        "paused" => "tạm dừng",
        "onTime" => "xong đúng hạn",
        "late" => "xong trễ hạn",
        "overdue" => "quá hạn",
        "key" => "trọng điểm",
        "tagged" => "có gắn NQ / NV quan trọng",
        "proof" => "có minh chứng sản phẩm",
        "isOwner" => "mình là người thực hiện chính",
        "isParticipant" => "mình tham gia",
        "isManaged" => "thuộc phạm vi mình quản lý",
        "type" => "loại",
        "group" => "nhóm",
        "unit" => "phòng",
        "status" => "trạng thái",
        "code" => "mã việc",
        "errors" => "số lỗi lớn",
        "delays" => "số lần chậm",
        "weight" => "hệ số",
        "daysLate" => "số ngày trễ",
        _ => return None,
    })
}

fn not_words(n: &str) -> Option<&'static str> {
    Some(match n {
        "done" => "chưa xong",
        "open" => "không còn mở",
        "cancelled" => "chưa huỷ",
        "paused" => "không tạm dừng",
        "onTime" => "không xong đúng hạn",
        "late" => "không trễ hạn",
        "overdue" => "không quá hạn",
        "key" => "không trọng điểm",
        "tagged" => "không gắn NQ / NV quan trọng",
        "proof" => "chưa có minh chứng sản phẩm",
        "isOwner" => "mình không là người thực hiện chính",
        "isParticipant" => "mình không tham gia",
        "isManaged" => "ngoài phạm vi mình quản lý",
        _ => return None,
    })
}

fn op_words(k: Kind) -> &'static str {
    match k {
        Kind::Add => "+",
        Kind::Sub => "-",
        Kind::Mul => "×",
        Kind::Quo => "/",
        Kind::Eql => "là",
        Kind::Neq => "khác",
        Kind::Lss => "<",
        Kind::Leq => "≤",
        Kind::Gtr => ">",
        Kind::Geq => "≥",
        Kind::In => "thuộc",
        Kind::Land => "và",
        Kind::Lor => "hoặc",
        _ => "",
    }
}

impl<'a> W<'a> {
    fn lookup(&self, e: &Expr) -> Option<(&'a Package, DeclRef)> {
        match e {
            Expr::Ident(x) => self.pkg.names.get(&x.name).map(|n| (self.pkg, n.decl)),
            Expr::Selector(x) => {
                if let Expr::Ident(id) = &x.x {
                    if let Some(p) = self.pkg.imports.get(&id.name) {
                        return p.names.get(&x.sel.name).map(|n| (p, n.decl));
                    }
                }
                None
            }
            _ => None,
        }
    }

    fn title(&self, d: Option<(&Package, DeclRef)>, name: String) -> String {
        let t = match d {
            Some((p, DeclRef::Param(i))) => p.params[i].title.clone(),
            Some((p, DeclRef::Measure(i))) => p.measures[i].title.clone(),
            Some((p, DeclRef::Kpi(i))) => p.kpis[i].title.clone(),
            _ => String::new(),
        };
        if t.is_empty() {
            name
        } else {
            t
        }
    }

    fn expr(&self, e: &Expr, row: bool) -> String {
        match e {
            Expr::Paren(x) => format!("({})", self.expr(&x.x, row)),
            Expr::Ident(x) => {
                if row {
                    if let Some(s) = field_words(&x.name) {
                        return s.into();
                    }
                }
                match x.name.as_str() {
                    "tasks" => return "các việc".into(),
                    "value" => return "giá trị".into(),
                    "target" => return "mục tiêu".into(),
                    _ => {}
                }
                self.title(self.lookup(e), x.name.clone())
            }
            Expr::Selector(_) => match self.lookup(e) {
                Some(d) => self.title(Some(d), expr_string(e)),
                None => expr_string(e),
            },
            Expr::Unary(x) => {
                if x.op == Kind::Not {
                    if let Expr::Ident(id) = &x.x {
                        if row {
                            if let Some(s) = not_words(&id.name) {
                                return s.into();
                            }
                        }
                        return format!("không {}", self.expr(&x.x, row));
                    }
                    if let Expr::Paren(_) = &x.x {
                        return format!("không {}", self.expr(&x.x, row));
                    }
                    return format!("không ({})", self.expr(&x.x, row));
                }
                format!("-{}", self.expr(&x.x, row))
            }
            Expr::Binary(x) => format!("{} {} {}", self.expr(&x.x, row), op_words(x.op), self.expr(&x.y, row)),
            Expr::Call(x) => self.call(x, row),
            Expr::List(x) => {
                let a: Vec<String> = x.elems.iter().map(|el| self.expr(el, row)).collect();
                format!("[{}]", a.join(", "))
            }
            _ => expr_string(e),
        }
    }

    fn args(&self, x: &CallExpr, row: bool) -> String {
        let a: Vec<String> = x.args.iter().map(|el| self.expr(el, row)).collect();
        a.join(", ")
    }

    fn call(&self, x: &CallExpr, row: bool) -> String {
        if let Expr::Selector(sel) = &x.fun {
            if self.lookup(&x.fun).is_none() {
                let set = self.set(&sel.x);
                return match sel.sel.name.as_str() {
                    "where" => format!("{} [{}]", set, self.args(x, true)),
                    "count" => format!("số {}", set),
                    "sum" => format!("tổng {} của {}", self.args(x, true), set),
                    "mean" => format!("trung bình {} của {}", self.args(x, true), set),
                    "min" => format!("nhỏ nhất {} của {}", self.args(x, true), set),
                    "max" => format!("lớn nhất {} của {}", self.args(x, true), set),
                    _ => expr_string(&Expr::Call(Box::new(x.clone()))),
                };
            }
        }
        let name = expr_string(&x.fun);
        match name.as_str() {
            "tag" => {
                if x.args.len() == 1 {
                    if let Expr::Str(s) = &x.args[0] {
                        return format!("gắn {}", s.value);
                    }
                }
            }
            "plan" => return format!("kế hoạch {}", self.args(x, row)),
            "prev" => return format!("kỳ trước của {}", self.args(x, row)),
            "min" => return format!("nhỏ nhất của ({})", self.args(x, row)),
            "max" => return format!("lớn nhất của ({})", self.args(x, row)),
            "mean" => return format!("trung bình của ({})", self.args(x, row)),
            "abs" => return format!("|{}|", self.args(x, row)),
            "clamp" => {
                if x.args.len() == 3 {
                    return format!(
                        "{} (giới hạn trong {}..{})",
                        self.expr(&x.args[0], row),
                        self.expr(&x.args[1], row),
                        self.expr(&x.args[2], row)
                    );
                }
            }
            "if" => {
                if x.args.len() == 3 {
                    return format!(
                        "({} nếu {}, không thì {})",
                        self.expr(&x.args[1], row),
                        self.expr(&x.args[0], row),
                        self.expr(&x.args[2], row)
                    );
                }
            }
            "coalesce" => {
                let a: Vec<String> = x.args.iter().map(|el| self.expr(el, row)).collect();
                return a.join(", nếu không có thì ");
            }
            _ => {}
        }
        format!("{}({})", name, self.args(x, row))
    }

    /// Tên một tập việc, vd "việc [đã xong]".
    fn set(&self, e: &Expr) -> String {
        match e {
            Expr::Ident(x) if x.name == "tasks" => return "việc".into(),
            Expr::Paren(x) => return self.set(&x.x),
            Expr::Call(x) => {
                if let Expr::Selector(sel) = &x.fun {
                    if sel.sel.name == "where" && self.lookup(&x.fun).is_none() {
                        return format!("{} [{}]", self.set(&sel.x), self.args(x, true));
                    }
                }
            }
            _ => {}
        }
        self.expr(e, false)
    }
}
