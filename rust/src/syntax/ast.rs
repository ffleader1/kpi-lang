//! Cây cú pháp — tương ứng `syntax/ast.go`.

use super::token::{Kind, Pos};

/// Một tệp .kpil đã phân tích.
#[derive(Clone, Debug, Default)]
pub struct File {
    pub path: String,
    pub package: Option<Ident>,
    pub imports: Vec<Import>,
    pub decls: Vec<Decl>,
}

/// `import "nd335"` hoặc `import nd "nd335"`.
#[derive(Clone, Debug)]
pub struct Import {
    pub pos: Pos,
    /// None: mặc định là phần cuối đường dẫn
    pub name: Option<Ident>,
    pub path: String,
}

/// Một khai báo cấp tệp (hoặc lồng trong khối: kpi, part).
#[derive(Clone, Debug)]
pub enum Decl {
    Unit(UnitDecl),
    Param(ParamDecl),
    Block(BlockDecl),
}

impl Decl {
    pub fn start(&self) -> Pos {
        match self {
            Decl::Unit(d) => d.pos.clone(),
            Decl::Param(d) => d.pos.clone(),
            Decl::Block(d) => d.pos.clone(),
        }
    }
}

/// `unit vong, nguoi, trieuDong = 1000000 VND`
#[derive(Clone, Debug)]
pub struct UnitDecl {
    pub pos: Pos,
    pub items: Vec<UnitItem>,
}

#[derive(Clone, Debug)]
pub struct UnitItem {
    pub name: Ident,
    /// v5: tên đọc, vd "tỷ đồng"
    pub title: Option<StringLit>,
    /// None = đơn vị đếm mới; Some = bí danh, vd 1000000 VND
    pub value: Option<Expr>,
}

/// `param tyLe = 30% in 0%..100%`
#[derive(Clone, Debug)]
pub struct ParamDecl {
    pub pos: Pos,
    pub name: Option<Ident>,
    pub default: Option<Expr>,
    pub range: Option<RangeExpr>,
    pub title: Option<StringLit>,
    /// có thể không có: `param x = 1 { what = "…", basis = […] }`
    pub body: Option<Block>,
}

/// Mọi khai báo dạng `từ-khóa Tên "Tiêu đề" … { … }` (measure, kpi, scale, grading, org,
/// template, part, policy).
#[derive(Clone, Debug)]
pub struct BlockDecl {
    pub pos: Pos,
    pub kind: Kind,
    pub name: Option<Ident>,
    pub title: Option<StringLit>,
    /// measure
    pub unit: Option<UnitExpr>,
    /// kpi lồng trong part (weight …), part (trọng số)
    pub weight: Option<Expr>,
    /// template (for …)
    pub selector: Option<Expr>,
    pub body: Option<Block>,
}

/// Phần thân `{ … }`.
#[derive(Clone, Debug)]
pub struct Block {
    pub lbrace: Pos,
    pub rbrace: Pos,
    pub items: Vec<Item>,
}

/// Một dòng trong thân khối.
#[derive(Clone, Debug)]
pub enum Item {
    Setting(Setting),
    Use(UseStmt),
    Level(LevelStmt),
    Grade(GradeStmt),
    Limit(LimitStmt),
    Block(BlockDecl),
}

impl Item {
    pub fn start(&self) -> Pos {
        match self {
            Item::Setting(x) => x.name.pos.clone(),
            Item::Use(x) => x.pos.clone(),
            Item::Level(x) => x.pos.clone(),
            Item::Grade(x) => x.title.pos.clone(),
            Item::Limit(x) => x.pos.clone(),
            Item::Block(x) => x.pos.clone(),
        }
    }
}

/// `ten = bieu_thuc`
#[derive(Clone, Debug)]
pub struct Setting {
    pub name: Ident,
    pub value: Expr,
}

/// `use HieuLuc weight 3` | `use nd335.SoLuong`
#[derive(Clone, Debug)]
pub struct UseStmt {
    pub pos: Pos,
    /// Ident hoặc Selector
    pub reference: Expr,
    pub weight: Option<Expr>,
}

/// (trong scale) `level "Hoàn thành tốt" 100%..110% target`
#[derive(Clone, Debug)]
pub struct LevelStmt {
    pub pos: Pos,
    pub title: StringLit,
    pub range: RangeExpr,
    pub target: bool,
}

/// (trong grading) `"Hoàn thành tốt nhiệm vụ" >= 70%`
#[derive(Clone, Debug)]
pub struct GradeStmt {
    pub title: StringLit,
    pub op_pos: Pos,
    /// Geq, Gtr, Lss, Leq
    pub op: Kind,
    pub value: Expr,
}

/// (trong grading) `limit "Xuất sắc" <= 20% of "Tốt"`
#[derive(Clone, Debug)]
pub struct LimitStmt {
    pub pos: Pos,
    pub grade: StringLit,
    pub ratio: Expr,
    pub of: StringLit,
}

// ───────────────────────── biểu thức ─────────────────────────

/// Một biểu thức.
#[derive(Clone, Debug)]
pub enum Expr {
    Ident(Ident),
    Number(NumberLit),
    Str(StringLit),
    Bool(BoolLit),
    List(ListLit),
    Map(MapLit),
    Unary(Box<UnaryExpr>),
    Binary(Box<BinaryExpr>),
    Call(Box<CallExpr>),
    Selector(Box<SelectorExpr>),
    Paren(Box<ParenExpr>),
    Range(Box<RangeExpr>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ident {
    pub pos: Pos,
    pub name: String,
}

/// `12 | 1.5e3 | 30% | 48 hour | 80000 (VND/employee)`
#[derive(Clone, Debug)]
pub struct NumberLit {
    pub pos: Pos,
    pub raw: String,
    pub value: f64,
    /// có dấu %
    pub percent: bool,
    /// đơn vị đi kèm
    pub unit: Option<UnitExpr>,
}

#[derive(Clone, Debug)]
pub struct StringLit {
    pub pos: Pos,
    pub value: String,
}

#[derive(Clone, Debug)]
pub struct BoolLit {
    pub pos: Pos,
    pub value: bool,
}

#[derive(Clone, Debug)]
pub struct ListLit {
    pub lbrack: Pos,
    pub elems: Vec<Expr>,
}

#[derive(Clone, Debug)]
pub struct MapEntry {
    pub key: Ident,
    pub value: Expr,
}

#[derive(Clone, Debug)]
pub struct MapLit {
    pub lbrace: Pos,
    pub entries: Vec<MapEntry>,
}

#[derive(Clone, Debug)]
pub struct UnaryExpr {
    pub op_pos: Pos,
    /// Sub, Not
    pub op: Kind,
    pub x: Expr,
}

#[derive(Clone, Debug)]
pub struct BinaryExpr {
    pub x: Expr,
    pub op_pos: Pos,
    pub op: Kind,
    pub y: Expr,
}

/// `f(a, b)` | `tasks.where(done).count()`
#[derive(Clone, Debug)]
pub struct CallExpr {
    pub fun: Expr,
    pub lparen: Pos,
    pub args: Vec<Expr>,
}

/// `x.ten`
#[derive(Clone, Debug)]
pub struct SelectorExpr {
    pub x: Expr,
    pub sel: Ident,
}

#[derive(Clone, Debug)]
pub struct ParenExpr {
    pub lparen: Pos,
    pub x: Expr,
}

/// `a..b`
#[derive(Clone, Debug)]
pub struct RangeExpr {
    pub lo: Expr,
    pub hi: Expr,
}

impl RangeExpr {
    pub fn start(&self) -> Pos {
        self.lo.start()
    }
}

/// `VND/employee` | `m^2` | `1`
#[derive(Clone, Debug)]
pub struct UnitExpr {
    pub pos: Pos,
    pub terms: Vec<UnitTerm>,
}

#[derive(Clone, Debug)]
pub struct UnitTerm {
    pub pos: Pos,
    /// "1" cho không thứ nguyên
    pub name: String,
    /// âm = ở mẫu số
    pub pow: i64,
}

impl Expr {
    /// Vị trí bắt đầu của biểu thức.
    pub fn start(&self) -> Pos {
        match self {
            Expr::Ident(x) => x.pos.clone(),
            Expr::Number(x) => x.pos.clone(),
            Expr::Str(x) => x.pos.clone(),
            Expr::Bool(x) => x.pos.clone(),
            Expr::List(x) => x.lbrack.clone(),
            Expr::Map(x) => x.lbrace.clone(),
            Expr::Unary(x) => x.op_pos.clone(),
            Expr::Binary(x) => x.x.start(),
            Expr::Call(x) => x.fun.start(),
            Expr::Selector(x) => x.x.start(),
            Expr::Paren(x) => x.lparen.clone(),
            Expr::Range(x) => x.lo.start(),
        }
    }

    pub fn ident(pos: Pos, name: &str) -> Expr {
        Expr::Ident(Ident { pos, name: name.to_string() })
    }
}

impl UnitExpr {
    /// In lại biểu thức đơn vị (`UnitExpr.String` của Go).
    pub fn to_text(&self) -> String {
        let mut b = String::new();
        for (i, t) in self.terms.iter().enumerate() {
            if i > 0 {
                b.push_str(if t.pow < 0 { "/" } else { "*" });
            } else if t.pow < 0 {
                b.push_str("1/");
            }
            b.push_str(&t.name);
            let a = t.pow.abs();
            if a != 1 {
                b.push_str(&format!("^{}", a));
            }
        }
        b
    }
}
