package syntax

// ───────────────────────── tệp & khai báo ─────────────────────────

// File là một tệp .kpil đã phân tích.
type File struct {
	Path    string
	Package *Ident
	Imports []*Import
	Decls   []Decl
}

// Import: import "nd335"  hoặc  import nd "nd335".
type Import struct {
	Pos  Pos
	Name *Ident // có thể nil: mặc định là phần cuối đường dẫn
	Path string
}

// Decl là một khai báo cấp tệp (hoặc lồng trong khối: kpi, part).
type Decl interface {
	Node
	declNode()
}

// UnitDecl: unit vong, nguoi, trieuDong = 1000000 VND
type UnitDecl struct {
	Pos   Pos
	Items []*UnitItem
}

type UnitItem struct {
	Name  *Ident
	Title *StringLit // v5: tên đọc, vd "tỷ đồng" (có thể không có)
	Value Expr       // nil = đơn vị đếm mới (thứ nguyên riêng); khác nil = bí danh, vd 1000000 VND
}

// ParamDecl: param tyLe = 30% in 0%..100%
type ParamDecl struct {
	Pos     Pos
	Name    *Ident
	Default Expr
	Range   *RangeExpr // có thể nil
	Title   *StringLit // có thể nil: param x "mô tả" = ...
	Body    *Block     // có thể nil: param x = 1 { what = "…", basis = […] }
}

// BlockDecl là mọi khai báo dạng  từ-khóa Tên "Tiêu đề" ... { ... }
//
//	measure Ten "Tiêu đề" đơn-vị { ... }
//	kpi     Ten "Tiêu đề" [weight biểu-thức] { ... }
//	scale   Ten { ... }
//	grading Ten { ... }
//	org     Ten "Tiêu đề" { ... }
//	template Ten "Tiêu đề" for biểu-thức { ... }
//	part    Ten "Tiêu đề" biểu-thức-trọng-số { ... }
//	policy  { ... }
//	doc     Ten "Tiêu đề" [{ ... }]          (thân tùy chọn)
type BlockDecl struct {
	Pos      Pos
	Kind     Kind // MEASURE, KPI, SCALE, GRADING, ORG, TEMPLATE, PART, POLICY, DOC, SUBJECT
	Name     *Ident
	Title    *StringLit
	Unit     *UnitExpr // measure
	Weight   Expr      // kpi lồng trong part (weight ...), part (trọng số)
	Selector Expr      // template (for ...)
	Body     *Block
}

func (*UnitDecl) declNode()  {}
func (*ParamDecl) declNode() {}
func (*BlockDecl) declNode() {}

// Block là phần thân { ... }.
type Block struct {
	Lbrace, Rbrace Pos
	Items          []Item
}

// Item là một dòng trong thân khối.
type Item interface {
	Node
	itemNode()
}

// Setting: ten = bieu_thuc
type Setting struct {
	Name  *Ident
	Value Expr
}

// UseStmt: use HieuLuc weight 3   |   use nd335.SoLuong
type UseStmt struct {
	Pos    Pos
	Ref    Expr // *Ident hoặc *SelectorExpr
	Weight Expr // có thể nil
}

// LevelStmt (trong scale): level "Hoàn thành tốt" 100%..110% target
type LevelStmt struct {
	Pos    Pos
	Title  *StringLit
	Range  *RangeExpr
	Target bool
}

// GradeStmt (trong grading): "Hoàn thành tốt nhiệm vụ" >= 70%
type GradeStmt struct {
	Title *StringLit
	OpPos Pos
	Op    Kind // GEQ, GTR, LSS, LEQ
	Value Expr
}

// LimitStmt (trong grading): limit "Xuất sắc" <= 20% of "Tốt"
type LimitStmt struct {
	Pos   Pos
	Grade *StringLit
	Ratio Expr
	Of    *StringLit
}

func (*Setting) itemNode()   {}
func (*UseStmt) itemNode()   {}
func (*LevelStmt) itemNode() {}
func (*GradeStmt) itemNode() {}
func (*LimitStmt) itemNode() {}
func (*BlockDecl) itemNode() {}

// ───────────────────────── biểu thức ─────────────────────────

// Node là mọi nút có vị trí.
type Node interface{ Start() Pos }

// Expr là một biểu thức.
type Expr interface {
	Node
	exprNode()
}

type Ident struct {
	Pos  Pos
	Name string
}

// NumberLit: 12 | 1.5e3 | 30% | 48 hour | 80000 (VND/employee)
type NumberLit struct {
	Pos     Pos
	Raw     string
	Value   float64
	Percent bool      // có dấu %
	Unit    *UnitExpr // đơn vị đi kèm, có thể nil
}

type StringLit struct {
	Pos   Pos
	Value string
}

type BoolLit struct {
	Pos   Pos
	Value bool
}

type ListLit struct {
	Lbrack Pos
	Elems  []Expr
}

type MapEntry struct {
	Key   *Ident // khóa luôn là tên: { self: 30%, manager: 70% }
	Value Expr
}

type MapLit struct {
	Lbrace  Pos
	Entries []*MapEntry
}

type UnaryExpr struct {
	OpPos Pos
	Op    Kind // SUB, NOT
	X     Expr
}

type BinaryExpr struct {
	X     Expr
	OpPos Pos
	Op    Kind
	Y     Expr
}

// CallExpr: f(a, b)  |  tasks.where(done).count()
type CallExpr struct {
	Fun    Expr
	Lparen Pos
	Args   []Expr
}

// SelectorExpr: x.ten
type SelectorExpr struct {
	X   Expr
	Sel *Ident
}

type ParenExpr struct {
	Lparen Pos
	X      Expr
}

// RangeExpr: a..b
type RangeExpr struct {
	Lo, Hi Expr
}

func (*Ident) exprNode()        {}
func (*NumberLit) exprNode()    {}
func (*StringLit) exprNode()    {}
func (*BoolLit) exprNode()      {}
func (*ListLit) exprNode()      {}
func (*MapLit) exprNode()       {}
func (*UnaryExpr) exprNode()    {}
func (*BinaryExpr) exprNode()   {}
func (*CallExpr) exprNode()     {}
func (*SelectorExpr) exprNode() {}
func (*ParenExpr) exprNode()    {}
func (*RangeExpr) exprNode()    {}

// UnitExpr: VND/employee  |  round/caddie/day  |  m^2  |  1
type UnitExpr struct {
	Pos   Pos
	Terms []UnitTerm
}

type UnitTerm struct {
	Pos  Pos
	Name string // "1" cho không thứ nguyên
	Pow  int    // âm = ở mẫu số
}

func (x *Import) Start() Pos       { return x.Pos }
func (x *UnitDecl) Start() Pos     { return x.Pos }
func (x *ParamDecl) Start() Pos    { return x.Pos }
func (x *BlockDecl) Start() Pos    { return x.Pos }
func (x *Setting) Start() Pos      { return x.Name.Pos }
func (x *UseStmt) Start() Pos      { return x.Pos }
func (x *LevelStmt) Start() Pos    { return x.Pos }
func (x *GradeStmt) Start() Pos    { return x.Title.Pos }
func (x *LimitStmt) Start() Pos    { return x.Pos }
func (x *Ident) Start() Pos        { return x.Pos }
func (x *NumberLit) Start() Pos    { return x.Pos }
func (x *StringLit) Start() Pos    { return x.Pos }
func (x *BoolLit) Start() Pos      { return x.Pos }
func (x *ListLit) Start() Pos      { return x.Lbrack }
func (x *MapLit) Start() Pos       { return x.Lbrace }
func (x *UnaryExpr) Start() Pos    { return x.OpPos }
func (x *BinaryExpr) Start() Pos   { return x.X.Start() }
func (x *CallExpr) Start() Pos     { return x.Fun.Start() }
func (x *SelectorExpr) Start() Pos { return x.X.Start() }
func (x *ParenExpr) Start() Pos    { return x.Lparen }
func (x *RangeExpr) Start() Pos    { return x.Lo.Start() }
func (x *UnitExpr) Start() Pos     { return x.Pos }
