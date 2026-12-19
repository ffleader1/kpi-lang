package kpil

import (
	"kpil/syntax"
)

// IR là dạng trung gian đã kiểm tra của một bộ KPI, để chương trình viết bằng ngôn ngữ khác
// (Rust, Python…) dùng mà không phải tự cài parser và bộ kiểm tra. Mọi đơn vị đã được suy ra,
// hằng số đã tính ra giá trị (theo đơn vị gốc), tham số đã thay giá trị đang dùng.
type IR struct {
	Version   string         `yaml:"kpil_ir" json:"kpil_ir"`
	Package   string         `yaml:"package" json:"package"`
	Imports   []string       `yaml:"imports,omitempty" json:"imports,omitempty"`
	Units     []IRUnit       `yaml:"units,omitempty" json:"units,omitempty"`
	Params    []IRParam      `yaml:"params,omitempty" json:"params,omitempty"`
	Measures  []IRMeasure    `yaml:"measures,omitempty" json:"measures,omitempty"`
	KPIs      []IRKPI        `yaml:"kpis,omitempty" json:"kpis,omitempty"`
	Scales    []IRScale      `yaml:"scales,omitempty" json:"scales,omitempty"`
	Gradings  []IRGrading    `yaml:"gradings,omitempty" json:"gradings,omitempty"`
	Org       *IREval        `yaml:"org,omitempty" json:"org,omitempty"`
	Templates []IREval       `yaml:"templates,omitempty" json:"templates,omitempty"`
	Docs      []IRDoc        `yaml:"docs,omitempty" json:"docs,omitempty"`
	Subjects  []IRSubject    `yaml:"subjects,omitempty" json:"subjects,omitempty"` // v5
	Std       map[string]*IR `yaml:"std,omitempty" json:"std,omitempty"`
}

// IRDoc: một văn bản căn cứ.
type IRDoc struct {
	Name   string `yaml:"name" json:"name"`
	Title  string `yaml:"title,omitempty" json:"title,omitempty"`
	Number string `yaml:"number,omitempty" json:"number,omitempty"`
	URL    string `yaml:"url,omitempty" json:"url,omitempty"`
	Note   string `yaml:"note,omitempty" json:"note,omitempty"`
}

// IRSubject (v5): một loại đối tượng được chấm, theo thứ tự khai báo.
type IRSubject struct {
	Name  string `yaml:"name" json:"name"`
	Title string `yaml:"title,omitempty" json:"title,omitempty"`
	What  string `yaml:"what,omitempty" json:"what,omitempty"`
	Note  string `yaml:"note,omitempty" json:"note,omitempty"`
	Kind  string `yaml:"kind,omitempty" json:"kind,omitempty"`
	Map   string `yaml:"map,omitempty" json:"map,omitempty"`
}

// IRBasis: một căn cứ: tên doc và vị trí trong văn bản.
type IRBasis struct {
	Doc string `yaml:"doc" json:"doc"`
	At  string `yaml:"at,omitempty" json:"at,omitempty"`
}

func basisIR(m Meta) []IRBasis {
	var out []IRBasis
	for _, b := range m.Basis {
		out = append(out, IRBasis{b.Doc, b.At})
	}
	return out
}

type IRUnit struct {
	Name  string         `yaml:"name" json:"name"`
	Dim   map[string]int `yaml:"dim" json:"dim"`
	Scale float64        `yaml:"scale" json:"scale"`
	Title string         `yaml:"title,omitempty" json:"title,omitempty"` // v5: tên đọc (chỉ trong danh sách units)
}

type IRParam struct {
	Name  string    `yaml:"name" json:"name"`
	Title string    `yaml:"title,omitempty" json:"title,omitempty"`
	Type  string    `yaml:"type,omitempty" json:"type,omitempty"` // "bool" cho tham số có/không; trống = số
	Value any       `yaml:"value" json:"value"`                   // số (đơn vị gốc) hoặc true/false
	Unit  *IRUnit   `yaml:"unit,omitempty" json:"unit,omitempty"`
	Min   *float64  `yaml:"min,omitempty" json:"min,omitempty"`
	Max   *float64  `yaml:"max,omitempty" json:"max,omitempty"`
	What  string    `yaml:"what,omitempty" json:"what,omitempty"`
	Note  string    `yaml:"note,omitempty" json:"note,omitempty"`
	Basis []IRBasis `yaml:"basis,omitempty" json:"basis,omitempty"`
}

type IRMeasure struct {
	Name     string    `yaml:"name" json:"name"`
	Title    string    `yaml:"title,omitempty" json:"title,omitempty"`
	Unit     IRUnit    `yaml:"unit" json:"unit"`
	Input    bool      `yaml:"input" json:"input"`
	From     any       `yaml:"from,omitempty" json:"from,omitempty"`
	Every    string    `yaml:"every,omitempty" json:"every,omitempty"`
	Source   string    `yaml:"source,omitempty" json:"source,omitempty"`
	Evidence string    `yaml:"evidence" json:"evidence"`
	Scope    string    `yaml:"scope" json:"scope"`
	Agg      string    `yaml:"agg,omitempty" json:"agg,omitempty"`
	What     string    `yaml:"what,omitempty" json:"what,omitempty"`
	Note     string    `yaml:"note,omitempty" json:"note,omitempty"`
	Basis    []IRBasis `yaml:"basis,omitempty" json:"basis,omitempty"`
	Feed     string    `yaml:"feed,omitempty" json:"feed,omitempty"` // v4: from = feed("…")
}

type IRKPI struct {
	Name         string             `yaml:"name" json:"name"`
	Title        string             `yaml:"title,omitempty" json:"title,omitempty"`
	Formula      any                `yaml:"formula,omitempty" json:"formula,omitempty"`
	FormulaText  string             `yaml:"formula_text,omitempty" json:"formula_text,omitempty"`
	Unit         IRUnit             `yaml:"unit" json:"unit"`
	Mode         string             `yaml:"mode" json:"mode"`
	Direction    string             `yaml:"direction,omitempty" json:"direction,omitempty"`
	Scale        string             `yaml:"scale,omitempty" json:"scale,omitempty"`
	Thresholds   []float64          `yaml:"thresholds,omitempty" json:"thresholds,omitempty"`
	Score        any                `yaml:"score,omitempty" json:"score,omitempty"`
	Target       *float64           `yaml:"target,omitempty" json:"target,omitempty"`
	TargetInput  bool               `yaml:"target_input,omitempty" json:"target_input,omitempty"`
	Review       map[string]float64 `yaml:"review,omitempty" json:"review,omitempty"`
	Descriptions []string           `yaml:"descriptions,omitempty" json:"descriptions,omitempty"`
	PersonOnly   bool               `yaml:"person_only,omitempty" json:"person_only,omitempty"`
	FormulaWords string             `yaml:"formula_words,omitempty" json:"formula_words,omitempty"`
	What         string             `yaml:"what,omitempty" json:"what,omitempty"`
	Note         string             `yaml:"note,omitempty" json:"note,omitempty"`
	Source       string             `yaml:"source,omitempty" json:"source,omitempty"`
	Basis        []IRBasis          `yaml:"basis,omitempty" json:"basis,omitempty"`
}

type IRScale struct {
	Name   string    `yaml:"name" json:"name"`
	Step   float64   `yaml:"step" json:"step"`
	Target int       `yaml:"target_level" json:"target_level"`
	Levels []IRLevel `yaml:"levels" json:"levels"`
}

type IRLevel struct {
	Name string  `yaml:"name" json:"name"`
	Lo   float64 `yaml:"from" json:"from"`
	Hi   float64 `yaml:"to" json:"to"`
}

type IRGrading struct {
	Name   string    `yaml:"name" json:"name"`
	Grades []IRGrade `yaml:"grades" json:"grades"`
	Limits []IRLimit `yaml:"limits,omitempty" json:"limits,omitempty"`
}

type IRGrade struct {
	Name string   `yaml:"name" json:"name"`
	From *float64 `yaml:"from,omitempty" json:"from,omitempty"`
}

type IRLimit struct {
	Grade string  `yaml:"grade" json:"grade"`
	Ratio float64 `yaml:"ratio" json:"ratio"`
	Of    string  `yaml:"of" json:"of"`
}

type IREval struct {
	Name     string   `yaml:"name" json:"name"`
	Title    string   `yaml:"title,omitempty" json:"title,omitempty"`
	Selector any      `yaml:"selector,omitempty" json:"selector,omitempty"`
	Grading  string   `yaml:"grading" json:"grading"`
	CappedBy string   `yaml:"capped_by,omitempty" json:"capped_by,omitempty"`
	Parts    []IRPart `yaml:"parts" json:"parts"`
	Watch    []string `yaml:"watch,omitempty" json:"watch,omitempty"`
	Subject  string   `yaml:"subject,omitempty" json:"subject,omitempty"` // v5
}

type IRPart struct {
	Name   string             `yaml:"name" json:"name"`
	Title  string             `yaml:"title,omitempty" json:"title,omitempty"`
	Weight float64            `yaml:"weight" json:"weight"`
	Score  any                `yaml:"score,omitempty" json:"score,omitempty"`
	Review map[string]float64 `yaml:"review,omitempty" json:"review,omitempty"`
	KPIs   []IRPartKPI        `yaml:"kpis,omitempty" json:"kpis,omitempty"`
	Local  []IRKPI            `yaml:"local_kpis,omitempty" json:"local_kpis,omitempty"`
	What   string             `yaml:"what,omitempty" json:"what,omitempty"`
	Note   string             `yaml:"note,omitempty" json:"note,omitempty"`
	Basis  []IRBasis          `yaml:"basis,omitempty" json:"basis,omitempty"`
}

type IRPartKPI struct {
	Ref    string  `yaml:"ref" json:"ref"` // tên KPI, hoặc gói.tên
	Weight float64 `yaml:"weight" json:"weight"`
}

func irUnit(u Unit) IRUnit { return IRUnit{Name: u.String(), Dim: u.Dim.clone(), Scale: unitScale(u)} }

// exprIR chuyển biểu thức thành cây dạng dữ liệu (xem spec/SPEC.md §12):
// {num} {str} {bool} {ref} {list} {op, args} {call, args} {method, recv, args}.
func exprIR(e syntax.Expr, units *UnitTable) any {
	switch x := e.(type) {
	case nil:
		return nil
	case *syntax.NumberLit:
		v := x.Value
		if x.Percent {
			v /= 100
		} else if x.Unit != nil {
			if u, err := units.FromExpr(x.Unit); err == nil {
				v *= u.Scale
			}
		}
		return map[string]any{"num": v}
	case *syntax.StringLit:
		return map[string]any{"str": x.Value}
	case *syntax.BoolLit:
		return map[string]any{"bool": x.Value}
	case *syntax.Ident:
		return map[string]any{"ref": x.Name}
	case *syntax.SelectorExpr:
		return map[string]any{"ref": syntax.ExprString(x)}
	case *syntax.ParenExpr:
		return exprIR(x.X, units)
	case *syntax.UnaryExpr:
		return map[string]any{"op": x.Op.String(), "args": []any{exprIR(x.X, units)}}
	case *syntax.BinaryExpr:
		return map[string]any{"op": x.Op.String(), "args": []any{exprIR(x.X, units), exprIR(x.Y, units)}}
	case *syntax.ListLit:
		var a []any
		for _, el := range x.Elems {
			a = append(a, exprIR(el, units))
		}
		return map[string]any{"list": a}
	case *syntax.CallExpr:
		var a []any
		for _, el := range x.Args {
			a = append(a, exprIR(el, units))
		}
		if sel, ok := x.Fun.(*syntax.SelectorExpr); ok {
			return map[string]any{"method": sel.Sel.Name, "recv": exprIR(sel.X, units), "args": a}
		}
		return map[string]any{"call": syntax.ExprString(x.Fun), "args": a}
	}
	return nil
}

func kpiIR(k *KPI) IRKPI {
	u := k.owner.Units
	x := IRKPI{Name: k.Name, Title: k.Title, Formula: exprIR(k.Formula, u), Unit: irUnit(k.Unit), Mode: k.Mode, Direction: k.Direction,
		Thresholds: k.Thresholds, Score: exprIR(k.ScoreExpr, u), Target: k.Target, TargetInput: k.TargetInput, Descriptions: k.Descr, PersonOnly: k.PersonOnly}
	if k.Formula != nil {
		x.FormulaText = syntax.ExprString(k.Formula)
		x.FormulaWords = Words(k.owner, k.Formula)
	}
	x.What, x.Note, x.Source, x.Basis = k.What, k.Note, k.Source, basisIR(k.Meta)
	if k.Scale != nil {
		x.Scale = k.Scale.Name
	}
	if k.Review != nil {
		x.Review = k.Review.Weights
	}
	return x
}

func evalIR(ev *Eval, pkg *Package) IREval {
	x := IREval{Name: ev.Name, Title: ev.Title, Selector: exprIR(ev.Selector, pkg.Units), CappedBy: ev.CappedBy}
	if ev.Subject != nil {
		x.Subject = ev.Subject.Name
	}
	if ev.Grading != nil {
		x.Grading = ev.Grading.Name
		if ev.Grading.Pkg != pkg.Name {
			x.Grading = ev.Grading.Pkg + "." + ev.Grading.Name
		}
	}
	for _, p := range ev.Parts {
		ip := IRPart{Name: p.Name, Title: p.Title, Weight: p.Weight, Score: exprIR(p.Score, pkg.Units), What: p.What, Note: p.Note, Basis: basisIR(p.Meta)}
		if p.Review != nil {
			ip.Review = p.Review.Weights
		}
		for _, it := range p.Items {
			ref := it.KPI.Name
			if it.KPI.owner != pkg {
				ref = it.KPI.Pkg + "." + it.KPI.Name
			}
			if it.KPI.Local {
				ip.Local = append(ip.Local, kpiIR(it.KPI))
			}
			ip.KPIs = append(ip.KPIs, IRPartKPI{ref, it.Weight})
		}
		x.Parts = append(x.Parts, ip)
	}
	for _, k := range ev.Watch {
		ref := k.Name
		if k.owner != pkg {
			ref = k.Pkg + "." + k.Name
		}
		x.Watch = append(x.Watch, ref)
	}
	return x
}

// BuildIR dựng IR của một gói đã kiểm tra (gồm cả các gói chuẩn được import).
func BuildIR(pkg *Package) *IR {
	ir := &IR{Version: "3", Package: pkg.Name}
	for _, name := range sortedKeys(pkg.Units.Custom()) {
		u := irUnit(Unit{pkg.Units.Custom()[name].Dim, pkg.Units.Custom()[name].Scale, name})
		u.Title = pkg.unitTitles[name]
		ir.Units = append(ir.Units, u)
	}
	for _, p := range pkg.Params {
		x := IRParam{Name: p.Name, Title: p.Title, Min: p.Lo, Max: p.Hi, What: p.What, Note: p.Note, Basis: basisIR(p.Meta)}
		if p.Bool {
			x.Type, x.Value = "bool", p.BoolValue
		} else {
			u := irUnit(p.Unit)
			x.Value, x.Unit = p.Value, &u
		}
		ir.Params = append(ir.Params, x)
	}
	for _, m := range pkg.Measures {
		x := IRMeasure{m.Name, m.Title, irUnit(m.Unit), m.Input, exprIR(m.From, pkg.Units), m.Every, m.Source, m.Evidence, m.Scope, "", m.What, m.Note, basisIR(m.Meta), m.Feed}
		if m.Input || m.Feed != "" {
			x.Agg = m.Agg
		}
		ir.Measures = append(ir.Measures, x)
	}
	for _, k := range pkg.KPIs {
		ir.KPIs = append(ir.KPIs, kpiIR(k))
	}
	for _, s := range pkg.Scales {
		x := IRScale{Name: s.Name, Step: s.Step, Target: s.Target + 1}
		for _, l := range s.Levels {
			x.Levels = append(x.Levels, IRLevel{l.Name, l.Lo, l.Hi})
		}
		ir.Scales = append(ir.Scales, x)
	}
	for _, g := range pkg.Gradings {
		x := IRGrading{Name: g.Name}
		for _, gr := range g.Grades {
			y := IRGrade{Name: gr.Name}
			if gr.From > -1e300 {
				f := gr.From
				y.From = &f
			}
			x.Grades = append(x.Grades, y)
		}
		for _, l := range g.Limits {
			x.Limits = append(x.Limits, IRLimit{l.Grade, l.Ratio, l.Of})
		}
		ir.Gradings = append(ir.Gradings, x)
	}
	if pkg.Org != nil {
		o := evalIR(pkg.Org, pkg)
		ir.Org = &o
	}
	for _, t := range pkg.Templates {
		ir.Templates = append(ir.Templates, evalIR(t, pkg))
	}
	for _, d := range pkg.Docs {
		ir.Docs = append(ir.Docs, IRDoc{d.Name, d.Title, d.Number, d.URL, d.Note})
	}
	for _, st := range pkg.Subjects {
		ir.Subjects = append(ir.Subjects, IRSubject{st.Name, st.Title, st.What, st.Note, st.Kind, st.Map})
	}
	for _, alias := range sortedKeys(pkg.Imports) {
		ir.Imports = append(ir.Imports, alias)
		if ir.Std == nil {
			ir.Std = map[string]*IR{}
		}
		ir.Std[alias] = BuildIR(pkg.Imports[alias])
	}
	return ir
}
