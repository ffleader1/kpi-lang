package kpil

import (
	"fmt"
	"math"
	"os"
	"sort"
	"strings"

	kpilpkgs "kpil/packages"
	"kpil/syntax"
)

// gói nhúng sẵn: ../packages/<ten>/<ten>.kpil. Chỉ để import kiểu cũ "kpil/<ten>" còn chạy.
var stdFS = kpilpkgs.FS

// StdSource trả mã nguồn một gói nhúng sẵn (vd "nd335").
func StdSource(name string) ([]byte, bool) {
	b, err := stdFS.ReadFile(name + "/" + name + ".kpil")
	return b, err == nil
}

// StdPackages liệt kê các gói nhúng sẵn.
func StdPackages() []string {
	ents, _ := stdFS.ReadDir(".")
	var out []string
	for _, e := range ents {
		out = append(out, e.Name())
	}
	return out
}

// ───────────────────────── mô hình sau kiểm tra ─────────────────────────

// Package là một gói KPIL đã kiểm tra (gói chính hoặc gói thư viện chuẩn).
type Package struct {
	Name      string
	Std       bool
	Units     *UnitTable
	Params    []*Param
	Measures  []*Measure
	KPIs      []*KPI // KPI cấp tệp
	Scales    []*Scale
	Gradings  []*Grading
	Org       *Eval
	Templates []*Eval
	Policy    *Policy
	Imports   map[string]*Package // bí danh → gói
	Docs      []*Doc              // văn bản căn cứ (doc)
	Subjects  []*SubjectType      // v5: loại đối tượng được chấm (subject)

	unitTitles map[string]string // v5: tên đọc của đơn vị tự khai (unit tyDong "tỷ đồng")

	names    map[string]any     // không gian tên cấp tệp
	termDims map[syntax.Pos]Dim // thứ nguyên của các phép tính trên tập việc (cho Term)
	// v4: trường việc và thuộc tính người gói dùng (cho HOST01, §17)
	usedFields map[string]syntax.Pos
	usedAttrs  map[string]syntax.Pos
}

// Doc: một văn bản căn cứ (doc Ten "Tiêu đề" { number = "…", url = "…" }).
type Doc struct {
	Name, Title string
	Number      string
	URL         string
	Note        string
	Pos         syntax.Pos
	used        bool
}

// SubjectType (v5, §18.1): một loại đối tượng được chấm. Chỉ để chương trình nhúng trình bày (mỗi
// loại một nhóm / một tab); không ảnh hưởng điểm.
type SubjectType struct {
	Meta
	Name, Title string
	Kind        string // people[].kind của loại này trong tệp số liệu, vd "co_so_gd"
	Map         string // tên bản đồ chương trình nhúng giữ (tuỳ chọn)
	Pos         syntax.Pos
	used        bool
}

// BasisRef: một căn cứ: văn bản (doc) và vị trí trong văn bản (tùy chọn), vd KH2027("PL2 mục XII.15").
type BasisRef struct {
	Doc string
	At  string
}

// Meta: phần mô tả cho người đọc (what, basis, note) của kpi, measure, part, param.
type Meta struct {
	What  string // đã thay {tham số} bằng giá trị đang dùng (v4, §17.2)
	Note  string
	Basis []BasisRef
	// chữ như viết trong tệp (còn {tham số}) và vị trí, cho DOC02
	whatSrc, noteSrc string
	whatPos, notePos syntax.Pos
}

// Lookup tìm một khai báo cấp tệp theo tên.
func (p *Package) Lookup(name string) any { return p.names[name] }

type Param struct {
	Meta
	Name, Title string
	Bool        bool // tham số có/không (true | false)
	BoolValue   bool
	Pkg         string
	owner       *Package
	Pos         syntax.Pos
	Value       float64 // đơn vị gốc
	Unit        Unit
	Lo, Hi      *float64
	Overridden  bool
	Raw         string // giá trị đang dùng, dạng nguồn
	defRaw      string // giá trị mặc định như viết trong tệp (cho DOC02)
	used        bool
}

type Measure struct {
	Meta
	Name, Title string
	Agg         string // last | sum | mean | min | max (gộp các kỳ của số nhập tay)
	Pkg         string
	owner       *Package
	Pos         syntax.Pos
	Unit        Unit
	From        syntax.Expr // nil = nhập tay (from = input) hoặc feed
	Input       bool
	Feed        string // v4: from = feed("…"): số do chương trình nhúng gửi trong feeds
	Every       string
	Source      string
	Evidence    string // required | optional | none
	Scope       string // org | person
	PersonOnly  bool
	decl        *syntax.BlockDecl
	at          map[string]syntax.Pos
	used        bool
	state       int
}

type KPI struct {
	Meta
	Source      string
	Name, Title string
	Pkg         string
	owner       *Package
	Pos         syntax.Pos
	Local       bool // khai báo lồng trong part
	Formula     syntax.Expr
	Dim         Dim
	DimOK       bool
	Unit        Unit
	Direction   string // up | down
	Mode        string // levels | score | review
	Thresholds  []float64
	ThrRaw      []string
	Scale       *Scale
	ScoreExpr   syntax.Expr
	Target      *float64
	TargetInput bool
	Review      *Review
	Descr       []string
	Every       string
	Evidence    string
	Note        string
	PersonOnly  bool
	Scorable    bool
	decl        *syntax.BlockDecl
	set         map[string]*syntax.Setting
	at          map[string]syntax.Pos
	used        bool
	state       int
}

// Review: các bên đánh giá và tỷ lệ.
type Review struct {
	Roles   []string
	Weights map[string]float64
	Pos     syntax.Pos
}

type PartItem struct {
	KPI    *KPI
	Kind   string  // points | pct | equal
	Value  float64 // điểm quan trọng hoặc tỷ lệ
	Weight float64 // tỷ lệ sau quy đổi (0..1)
	Pos    syntax.Pos
}

type Part struct {
	Meta
	Name, Title string
	Pos         syntax.Pos
	Weight      float64 // 0..1
	Items       []*PartItem
	Score       syntax.Expr
	Review      *Review
}

// Eval là một khối đánh giá: org (KPI cấp tổ chức) hoặc template (KPI cá nhân theo khuôn).
type Eval struct {
	Kind        string // org | template
	Name, Title string
	Pkg         string
	Pos         syntax.Pos
	Selector    syntax.Expr
	Grading     *Grading
	Parts       []*Part
	CappedBy    string       // "org" = xếp loại không cao hơn tổ chức
	Watch       []*KPI       // chỉ báo theo dõi, không tính điểm
	Subject     *SubjectType // v5: loại đối tượng (subject = ten)
	locals      map[string]*KPI
}

type Scale struct {
	Name   string
	Pos    syntax.Pos
	Levels []*Level
	Step   float64 // 0..1
	Target int
}

type Level struct {
	Name   string
	Lo, Hi float64 // 0..1.2
	Target bool
	Pos    syntax.Pos
}

type Grade struct {
	Name        string
	From, Below float64 // -Inf / +Inf nếu mở
	Pos         syntax.Pos
}

type Limit struct {
	Grade, Of string
	Ratio     float64
	Pos       syntax.Pos
}

type Grading struct {
	Name   string
	Pkg    string
	Pos    syntax.Pos
	Grades []*Grade
	Limits []*Limit
}

// GradeOf tra loại theo điểm (0..1).
func (g *Grading) GradeOf(score float64) string {
	for _, x := range g.Grades {
		if score+1e-9 >= x.From && (score < x.Below-1e-9 || math.IsInf(x.Below, 1)) {
			return x.Name
		}
	}
	return "?"
}

// Rank: thứ hạng của loại (0 = thấp nhất).
func (g *Grading) Rank(name string) int {
	for i, x := range g.Grades {
		if x.Name == name {
			return i
		}
	}
	return -1
}

type Policy struct {
	sev             map[string]Severity
	WeightsMismatch string  // normalize | bonus | as_is
	QualitativeMax  float64 // 0..1
	MaxKPIs         int
}

func defaultPolicy() *Policy {
	return &Policy{sev: map[string]Severity{}, QualitativeMax: 0.5, MaxKPIs: 10}
}

// ───────────────────────── biên dịch ─────────────────────────

// Options cho Compile.
type Options struct {
	Params map[string]string // giá trị tham số truyền từ ngoài: tên → biểu thức (vd "40%")
	// v4: những gì chương trình nhúng gửi; có thì kiểm tra HOST01 (§17.1). nil = không kiểm tra.
	Host *Host
}

// CompileFiles đọc, phân tích và kiểm tra các tệp của một gói.
func CompileFiles(paths []string, opt Options) (*Package, *Diags) {
	var files []*syntax.File
	d := &Diags{}
	for _, p := range paths {
		src, err := os.ReadFile(p)
		if err != nil {
			d.add("PKG01", syntax.Pos{File: p}, "", err.Error(), "")
			continue
		}
		f, errs := syntax.Parse(p, src)
		for _, e := range errs {
			d.add(e.Code, e.Pos, "", e.Msg, "")
		}
		files = append(files, f)
	}
	if len(d.List) > 0 {
		// Có lỗi cú pháp: chỉ báo lỗi cú pháp (như trình biên dịch Go), không kiểm tra ngữ nghĩa
		// trên một cây dở dang — tránh lỗi dây chuyền gây nhiễu.
		return syntaxOnly(files, d)
	}
	pkg, d2 := Compile(files, opt)
	d.List = append(d.List, d2.List...)
	d.policy = d2.policy
	return pkg, d
}

// CompileSource tiện cho test: một tệp từ chuỗi.
func CompileSource(name, src string, opt Options) (*Package, *Diags) {
	d := &Diags{}
	f, errs := syntax.Parse(name, []byte(src))
	for _, e := range errs {
		d.add(e.Code, e.Pos, "", e.Msg, "")
	}
	if len(d.List) > 0 {
		return syntaxOnly([]*syntax.File{f}, d)
	}
	pkg, d2 := Compile([]*syntax.File{f}, opt)
	d.List = append(d.List, d2.List...)
	d.policy = d2.policy
	return pkg, d
}

// syntaxOnly trả một gói rỗng kèm các lỗi cú pháp (và lỗi đọc tệp).
func syntaxOnly(files []*syntax.File, d *Diags) (*Package, *Diags) {
	pkg := &Package{Units: NewUnitTable(), Imports: map[string]*Package{}, names: map[string]any{}, Policy: defaultPolicy()}
	pkg.Name = mainPackage(files)
	d.policy = pkg.Policy
	d.Sort()
	return pkg, d
}

// loadStd biên dịch một gói chuẩn (mỗi lần import một bản riêng, để tham số truyền vào không lẫn giữa các lần chạy).
func loadStd(name string) (*Package, error) {
	src, ok := StdSource(name)
	if !ok {
		return nil, fmt.Errorf("không có gói chuẩn %q (có: %s)", "kpil/"+name, strings.Join(StdPackages(), ", "))
	}
	f, errs := syntax.Parse("kpil/"+name+".kpil", src)
	if len(errs) > 0 {
		return nil, fmt.Errorf("lỗi nội bộ trong gói chuẩn %s: %v", name, errs[0])
	}
	p, d := Compile([]*syntax.File{f}, Options{})
	if d.Count(Error) > 0 {
		return nil, fmt.Errorf("lỗi nội bộ trong gói chuẩn %s: %s", name, d.List[0])
	}
	p.Std = true
	return p, nil
}

// isBundled: import kiểu cũ "kpil/<ten>" (gói nhúng sẵn); còn lại là gói truyền kèm.
func isBundled(path string) bool { return strings.HasPrefix(path, "kpil/") }

// mainPackage: tên gói chính — gói đầu tiên không bị tệp của gói khác import (SPEC §2).
func mainPackage(files []*syntax.File) string {
	imported := map[string]bool{}
	for _, f := range files {
		if f == nil || f.Package == nil {
			continue
		}
		for _, im := range f.Imports {
			if im.Path != f.Package.Name {
				imported[im.Path] = true
			}
		}
	}
	first := ""
	for _, f := range files {
		if f == nil || f.Package == nil {
			continue
		}
		if !imported[f.Package.Name] {
			return f.Package.Name
		}
		if first == "" {
			first = f.Package.Name
		}
	}
	return first
}

// Compile kiểm tra các tệp đã phân tích: các tệp của gói chính và của các gói mà nó import.
func Compile(files []*syntax.File, opt Options) (*Package, *Diags) {
	pol := defaultPolicy()
	d := &Diags{policy: pol}
	pkg := &Package{Units: NewUnitTable(), Imports: map[string]*Package{}, names: map[string]any{}, Policy: pol, termDims: map[syntax.Pos]Dim{}}
	c := &checker{pkg: pkg, d: d, opt: opt}
	pkg.Name = mainPackage(files)
	// tách tệp của gói chính và tệp của các gói được import
	wanted := map[string]bool{}
	for _, f := range files {
		if f != nil && f.Package != nil && f.Package.Name == pkg.Name {
			for _, im := range f.Imports {
				wanted[im.Path] = true
			}
		}
	}
	var own []*syntax.File
	given := map[string][]*syntax.File{}
	for _, f := range files {
		if f != nil && f.Package != nil && f.Package.Name != pkg.Name && wanted[f.Package.Name] {
			given[f.Package.Name] = append(given[f.Package.Name], f)
		} else {
			own = append(own, f)
		}
	}
	// gói được import có lỗi: chỉ báo lỗi của nó, không kiểm tra gói chính (tránh lỗi dây chuyền)
	for _, name := range sortedKeys(given) {
		_, gd := Compile(given[name], Options{})
		for _, x := range gd.List {
			if x.Severity == Error {
				d.List = append(d.List, x)
			}
		}
	}
	if len(d.List) > 0 {
		return pkg, d
	}
	files = own
	for _, f := range files {
		if f == nil || f.Package == nil {
			continue
		}
		if pkg.Name != f.Package.Name {
			d.add("PKG01", f.Package.Pos, "", fmt.Sprintf("tệp thuộc package '%s' nhưng các tệp khác thuộc '%s' — mọi tệp phải cùng một package", f.Package.Name, pkg.Name), "")
		}
		for _, im := range f.Imports {
			c.importPkg(im, given)
		}
	}
	c.collect(files)
	c.run()
	interpolate(pkg)
	if opt.Host != nil && d.Count(Error) == 0 {
		checkHost(pkg, opt.Host, d)
	}
	return pkg, d
}

func (c *checker) importPkg(im *syntax.Import, given map[string][]*syntax.File) {
	path := im.Path
	if !isBundled(path) && given[path] == nil {
		msg := fmt.Sprintf("import %q: không có gói này trong các tệp truyền vào; truyền kèm tệp .kpil có dòng 'package %s'", path, path)
		if path == c.pkg.Name {
			msg = fmt.Sprintf("import %q: gói không import chính nó", path)
		}
		c.d.add("PKG01", im.Pos, "", msg, "")
		return
	}
	name := strings.TrimPrefix(path, "kpil/")
	alias := name
	if im.Name != nil {
		alias = im.Name.Name
	}
	var p *Package
	if isBundled(path) {
		var err error
		if p, err = loadStd(name); err != nil {
			c.d.add("PKG01", im.Pos, "", err.Error(), "")
			return
		}
	} else {
		// mỗi lần import một bản riêng, như gói nhúng sẵn; lỗi đã báo ở Compile
		p, _ = Compile(given[path], Options{})
		p.Std = true
	}
	if old, ok := c.pkg.Imports[alias]; ok && old != p {
		c.d.add("PKG01", im.Pos, "", fmt.Sprintf("bí danh '%s' đã dùng cho gói khác", alias), "")
		return
	}
	c.pkg.Imports[alias] = p
}

func sortedKeys[V any](m map[string]V) []string {
	out := make([]string, 0, len(m))
	for k := range m {
		out = append(out, k)
	}
	sort.Strings(out)
	return out
}

func (ev *Eval) owner() *Package { return nil }
