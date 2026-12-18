package kpil

import (
	"fmt"
	"math"
	"sort"
	"strings"

	"kpil/syntax"
)

// TK là loại giá trị trong biểu thức.
type TK int

const (
	TBad   TK = iota // đã có lỗi, không báo thêm
	TNum             // số có thứ nguyên
	TBool            // đúng/sai
	TStr             // chuỗi
	TTasks           // tập việc
	TList            // danh sách
	TMap             // { khóa: giá trị }
)

// Type là kiểu của một biểu thức.
type Type struct {
	K    TK
	Dim  Dim
	Elem *Type
}

func num(d Dim) Type { return Type{K: TNum, Dim: d} }

var (
	tBool  = Type{K: TBool}
	tStr   = Type{K: TStr}
	tTasks = Type{K: TTasks}
	tBad   = Type{K: TBad}
)

func (t Type) String() string {
	switch t.K {
	case TNum:
		if t.Dim.Dimensionless() {
			return "số (không đơn vị)"
		}
		return "số có đơn vị " + t.Dim.String()
	case TBool:
		return "giá trị đúng/sai"
	case TStr:
		return "chuỗi"
	case TTasks:
		return "tập việc"
	case TList:
		if t.Elem != nil {
			return "danh sách " + t.Elem.String()
		}
		return "danh sách"
	case TMap:
		return "{ khóa: giá trị }"
	}
	return "?"
}

type envKind int

const (
	eFormula  envKind = iota // formula của kpi, from của measure
	eScore                   // score của kpi: value, target
	ePart                    // score của part: tên các KPI trong part
	eSelector                // điều kiện for của template: trường của người
)

type env struct {
	c            *checker
	kind         envKind
	subj         string
	pkg          *Package
	kpi          *KPI
	part         *Part
	row          bool // đang ở trong tasks.where(...)/sum(...): tên trường của việc
	person       bool // có dùng dữ liệu theo người
	usedValue    bool
	measureCycle map[string]bool
}

func (en *env) sub(row bool) *env {
	n := *en
	n.row = row
	return &n
}

// Trường của một việc (trong tasks.where(...), tasks.sum(...) …).
var taskFields = map[string]Type{
	"done": tBool, "tagged": tBool, "proof": tBool, "open": tBool, "cancelled": tBool, "paused": tBool, "onTime": tBool, "late": tBool, "overdue": tBool, "key": tBool,
	"isOwner": tBool, "isParticipant": tBool, "isManaged": tBool,
	"type": tStr, "group": tStr, "unit": tStr, "status": tStr, "code": tStr,
	"errors": num(Dim{}), "delays": num(Dim{}), "weight": num(Dim{}), "daysLate": num(Dim{"time": 1}),
}

var personTaskFields = map[string]bool{"isOwner": true, "isParticipant": true, "isManaged": true}

// Trường của một người (trong điều kiện for của template).
var personFields = map[string]Type{"id": tStr, "name": tStr, "title": tStr, "unit": tStr, "scope": tStr, "kind": tStr}

var builtinFuncs = map[string]string{
	"plan": "plan(m): giá trị kế hoạch của measure m", "prev": "prev(m): giá trị kỳ trước của measure m",
	"abs": "abs(x)", "min": "min(a, b, …)", "max": "max(a, b, …)", "mean": "mean(a, b, …): trung bình cộng",
	"clamp": "clamp(x, thấp, cao)", "tag": "tag(\"NQ57\"): việc có gắn tag này không",
	"coalesce": "coalesce(a, b, …): giá trị đầu tiên tính được (bỏ qua giá trị thiếu số liệu)",
	"attr":     "attr(\"khoi\"): thuộc tính của người (chỉ trong for của template)",
	"if":       "if(điều kiện, a, b): a nếu điều kiện đúng, không thì b",
	"feed":     "feed(\"giai_ngan\"): nguồn số liệu tự động (chỉ dùng làm from của measure)",
}

var taskMethods = map[string]string{"where": "where(điều kiện)", "count": "count()", "sum": "sum(biểu thức)",
	"mean": "mean(biểu thức)", "min": "min(biểu thức)", "max": "max(biểu thức)"}

func (c *checker) typeOf(e syntax.Expr, en *env) Type {
	switch x := e.(type) {
	case *syntax.NumberLit:
		if x.Percent {
			return num(Dim{})
		}
		if x.Unit != nil {
			u, err := c.pkg.Units.FromExpr(x.Unit)
			if err != nil {
				c.err("SYN03", x.Unit.Pos, en.subj, err.Error())
				return tBad
			}
			return num(u.Dim)
		}
		return num(Dim{})
	case *syntax.StringLit:
		return tStr
	case *syntax.BoolLit:
		return tBool
	case *syntax.ParenExpr:
		return c.typeOf(x.X, en)
	case *syntax.Ident:
		return c.identType(x, en)
	case *syntax.SelectorExpr:
		if d := c.resolve(x); d != nil {
			return c.declType(d, x, en)
		}
		if id, ok := x.X.(*syntax.Ident); ok {
			if p, ok := c.pkg.Imports[id.Name]; ok {
				c.err("REF01", x.Sel.Pos, en.subj, fmt.Sprintf("gói '%s' không có '%s'%s", id.Name, x.Sel.Name, suggest(x.Sel.Name, sortedKeys(p.names))))
				return tBad
			}
		}
		t := c.typeOf(x.X, en)
		if t.K == TTasks {
			if _, ok := taskMethods[x.Sel.Name]; ok {
				c.err("TYP02", x.Sel.Pos, en.subj, fmt.Sprintf("'%s' là phương thức, cần gọi kèm (): %s", x.Sel.Name, taskMethods[x.Sel.Name]))
			} else {
				c.err("REF01", x.Sel.Pos, en.subj, fmt.Sprintf("tập việc không có '%s' (có: where, count, sum, mean, min, max)", x.Sel.Name))
			}
			return tBad
		}
		if t.K != TBad {
			c.err("TYP01", x.Sel.Pos, en.subj, fmt.Sprintf("không dùng được '.%s' trên %s", x.Sel.Name, t))
		}
		return tBad
	case *syntax.CallExpr:
		return c.callType(x, en)
	case *syntax.UnaryExpr:
		t := c.typeOf(x.X, en)
		if t.K == TBad {
			return t
		}
		if x.Op == syntax.SUB {
			if t.K != TNum {
				c.err("TYP01", x.OpPos, en.subj, fmt.Sprintf("dấu '-' cần một số, nhưng gặp %s", t))
				return tBad
			}
			return t
		}
		if t.K != TBool {
			c.err("TYP01", x.OpPos, en.subj, fmt.Sprintf("dấu '!' (phủ định) cần giá trị đúng/sai, nhưng gặp %s", t))
			return tBad
		}
		return tBool
	case *syntax.BinaryExpr:
		return c.binaryType(x, en)
	case *syntax.ListLit:
		var elem *Type
		for _, el := range x.Elems {
			t := c.typeOf(el, en)
			if t.K == TBad {
				return tBad
			}
			if elem == nil {
				tt := t
				elem = &tt
			} else if elem.K != t.K || (t.K == TNum && !elem.Dim.Equal(t.Dim)) {
				c.err("TYP01", el.Start(), en.subj, fmt.Sprintf("các phần tử của danh sách phải cùng kiểu (%s và %s)", elem, t))
				return tBad
			}
		}
		return Type{K: TList, Elem: elem}
	case *syntax.MapLit:
		c.err("TYP01", x.Lbrace, en.subj, "{ … } chỉ dùng cho review, không dùng trong biểu thức")
		return tBad
	case *syntax.RangeExpr:
		c.err("TYP01", x.Start(), en.subj, "khoảng a..b chỉ dùng trong param và level")
		return tBad
	}
	return tBad
}

func (c *checker) identType(x *syntax.Ident, en *env) Type {
	n := x.Name
	if n == "_" {
		return tBad // chỗ parser đã báo lỗi
	}
	if en.row {
		if t, ok := taskFields[n]; ok {
			if personTaskFields[n] {
				en.person = true
			}
			c.pkg.noteField(n, x.Pos)
			return t
		}
	}
	switch en.kind {
	case eSelector:
		if t, ok := personFields[n]; ok {
			return t
		}
	case eScore:
		switch n {
		case "value":
			en.usedValue = true
			return num(en.kpi.Dim)
		case "target":
			if en.kpi.Target == nil && !en.kpi.TargetInput {
				c.errh("REF01", x.Pos, en.subj, "score dùng 'target' nhưng KPI chưa khai báo target", "Thêm target = <giá trị> hoặc target = input (mỗi người một mục tiêu, nhập trong số liệu).")
				return tBad
			}
			return num(en.kpi.Dim)
		}
	case ePart:
		for _, it := range en.part.Items {
			if it.KPI.Name == n {
				return num(Dim{})
			}
		}
	case eFormula:
		if n == "tasks" {
			if en.row {
				c.err("CTX01", x.Pos, en.subj, "không lồng 'tasks' bên trong where/sum/mean của chính nó")
				return tBad
			}
			return tTasks
		}
	}
	if n == "input" {
		c.err("CTX01", x.Pos, en.subj, "'input' chỉ dùng ở 'from = input' (measure nhập tay) hoặc 'target = input'")
		return tBad
	}
	if _, ok := taskFields[n]; ok && !en.row {
		c.errh("CTX01", x.Pos, en.subj, fmt.Sprintf("'%s' là trường của một việc, chỉ dùng bên trong tasks.where(…), tasks.sum(…), tasks.mean(…)", n), "")
		return tBad
	}
	if d, ok := c.pkg.names[n]; ok {
		return c.declType(d, x, en)
	}
	if _, ok := builtinFuncs[n]; ok {
		c.err("TYP02", x.Pos, en.subj, fmt.Sprintf("'%s' là hàm, cần gọi kèm (): %s", n, builtinFuncs[n]))
		return tBad
	}
	if _, isUnit := c.pkg.Units.atom(n); isUnit {
		c.errh("SYN03", x.Pos, en.subj, fmt.Sprintf("'%s' là tên đơn vị, không đứng một mình trong biểu thức", n),
			"Đại lượng có đơn vị ghép viết trong ngoặc ngay sau số, vd 80000 (VND/employee), 5 (km/hour).")
		return tBad
	}
	c.errh("REF01", x.Pos, en.subj, fmt.Sprintf("'%s' chưa được khai báo%s", n, suggest(n, c.candidates(en))), contextHint(en))
	return tBad
}

func contextHint(en *env) string {
	switch en.kind {
	case eSelector:
		return "Trong 'for' chỉ dùng: id, name, title, unit, scope, kind, attr(\"…\") và param."
	case eScore:
		return "Trong score của kpi dùng: value, target, param."
	case ePart:
		return "Trong score của part dùng: tên các KPI trong part và param."
	}
	if en.row {
		return "Trong where/sum/mean dùng trường của việc: done, open, cancelled, onTime, late, overdue, key, tagged, proof, isOwner, isParticipant, isManaged, type, group, unit, status, errors, delays, weight, daysLate, tag(\"…\")"
	}
	return ""
}

func (c *checker) candidates(en *env) []string {
	var out []string
	for n := range c.pkg.names {
		out = append(out, n)
	}
	if en.row {
		for n := range taskFields {
			out = append(out, n)
		}
	}
	switch en.kind {
	case eSelector:
		for n := range personFields {
			out = append(out, n)
		}
	case eScore:
		out = append(out, "value", "target")
	case ePart:
		for _, it := range en.part.Items {
			out = append(out, it.KPI.Name)
		}
	case eFormula:
		out = append(out, "tasks")
	}
	return out
}

func (c *checker) declType(d any, at syntax.Expr, en *env) Type {
	switch v := d.(type) {
	case *Param:
		v.used = true
		if v.Bool {
			return tBool
		}
		return num(v.Unit.Dim)
	case *Measure:
		if en.kind != eFormula || en.row {
			c.err("CTX01", at.Start(), en.subj, fmt.Sprintf("measure '%s' chỉ dùng trong formula của kpi hoặc from của measure", v.Name))
			return tBad
		}
		v.used = true
		if v.owner == c.pkg && v.From != nil && v.state != 2 {
			if v.state == 1 || (en.measureCycle != nil && en.measureCycle[v.Name]) {
				c.err("REF03", at.Start(), en.subj, fmt.Sprintf("tham chiếu vòng tròn qua measure '%s'", v.Name))
				return tBad
			}
			c.measureFrom(v, en.measureCycle)
		}
		if v.PersonOnly {
			en.person = true
		}
		return num(v.Unit.Dim)
	case *KPI:
		if en.kind != eFormula || en.row {
			c.err("CTX01", at.Start(), en.subj, fmt.Sprintf("kpi '%s' chỉ được tham chiếu trong formula", v.Name))
			return tBad
		}
		v.used = true
		if v.state == 1 {
			c.err("REF03", at.Start(), en.subj, fmt.Sprintf("tham chiếu vòng tròn qua kpi '%s'", v.Name))
			return tBad
		}
		if v.owner == c.pkg {
			c.inferKPI(v, en)
		}
		if v.Formula == nil {
			c.err("TYP01", at.Start(), en.subj, fmt.Sprintf("kpi '%s' không có formula nên không dùng làm giá trị được", v.Name))
			return tBad
		}
		if !v.DimOK {
			return tBad
		}
		if v.PersonOnly {
			en.person = true
		}
		return num(v.Dim)
	}
	c.err("TYP01", at.Start(), en.subj, fmt.Sprintf("'%s' là %s, không dùng trong biểu thức", syntax.ExprString(at), kindOf(d)))
	return tBad
}

func (c *checker) callType(x *syntax.CallExpr, en *env) Type {
	if sel, ok := x.Fun.(*syntax.SelectorExpr); ok && c.resolve(sel) == nil {
		t := c.typeOf(sel.X, en)
		if t.K == TBad {
			return tBad
		}
		if t.K != TTasks {
			c.err("TYP01", sel.Sel.Pos, en.subj, fmt.Sprintf("không gọi được '.%s(…)' trên %s", sel.Sel.Name, t))
			return tBad
		}
		return c.methodType(sel.Sel, x, en)
	}
	id, ok := x.Fun.(*syntax.Ident)
	if !ok {
		c.err("TYP02", x.Fun.Start(), en.subj, fmt.Sprintf("'%s' không phải hàm", syntax.ExprString(x.Fun)))
		return tBad
	}
	args := func() ([]Type, bool) {
		var ts []Type
		for _, a := range x.Args {
			t := c.typeOf(a, en)
			if t.K == TBad {
				return nil, false
			}
			ts = append(ts, t)
		}
		return ts, true
	}
	arity := func(min, max int) bool {
		if len(x.Args) < min || (max >= 0 && len(x.Args) > max) {
			c.err("TYP02", x.Lparen, en.subj, fmt.Sprintf("%s nhận %s đối số, đang có %d", builtinFuncs[id.Name], arityText(min, max), len(x.Args)))
			return false
		}
		return true
	}
	sameNums := func(ts []Type) (Type, bool) {
		for i, t := range ts {
			if t.K != TNum {
				c.err("TYP01", x.Args[i].Start(), en.subj, fmt.Sprintf("%s cần số, nhưng đối số thứ %d là %s", id.Name, i+1, t))
				return tBad, false
			}
			if !t.Dim.Equal(ts[0].Dim) {
				c.err("UNI01", x.Args[i].Start(), en.subj, fmt.Sprintf("%s: các đối số phải cùng đơn vị (%s và %s)", id.Name, ts[0].Dim, t.Dim))
				return tBad, false
			}
		}
		return ts[0], true
	}
	switch id.Name {
	case "plan", "prev":
		if en.kind != eFormula || en.row {
			c.err("CTX01", id.Pos, en.subj, id.Name+"() chỉ dùng trong formula")
			return tBad
		}
		if !arity(1, 1) {
			return tBad
		}
		m, ok := c.resolve(x.Args[0]).(*Measure)
		if !ok {
			c.err("TYP02", x.Args[0].Start(), en.subj, id.Name+"() chỉ nhận tên một measure, vd "+id.Name+"(doanhThu)")
			return tBad
		}
		if !m.Input && m.Feed == "" {
			c.errh("CTX01", x.Args[0].Start(), en.subj, fmt.Sprintf("measure '%s' tính từ dữ liệu việc nên không có %s; %s() chỉ dùng cho measure nhập tay (from = input) hoặc lấy từ feed", m.Name, map[string]string{"plan": "kế hoạch", "prev": "số kỳ trước"}[id.Name], id.Name), "")
			return tBad
		}
		m.used = true
		if m.PersonOnly {
			en.person = true
		}
		return num(m.Unit.Dim)
	case "if":
		if !arity(3, 3) {
			return tBad
		}
		ts, ok := args()
		if !ok {
			return tBad
		}
		if ts[0].K != TBool {
			c.err("TYP01", x.Args[0].Start(), en.subj, fmt.Sprintf("if cần điều kiện đúng/sai ở đối số thứ nhất, nhưng là %s", ts[0]))
			return tBad
		}
		for i := 1; i <= 2; i++ {
			if ts[i].K != TNum {
				c.err("TYP01", x.Args[i].Start(), en.subj, fmt.Sprintf("if cần số ở đối số thứ %d, nhưng là %s", i+1, ts[i]))
				return tBad
			}
		}
		if !ts[2].Dim.Equal(ts[1].Dim) {
			c.err("UNI01", x.Args[2].Start(), en.subj, fmt.Sprintf("if: hai nhánh phải cùng đơn vị (%s và %s)", ts[1].Dim, ts[2].Dim))
			return tBad
		}
		return ts[1]
	case "feed":
		c.errh("CTX01", id.Pos, en.subj, "feed(…) chỉ dùng làm nguồn của measure", `vd: measure kinhPhi VND { from = feed("giai_ngan") }`)
		return tBad
	case "attr":
		if en.kind != eSelector {
			c.err("CTX01", id.Pos, en.subj, "attr(…) chỉ dùng trong điều kiện for của template")
			return tBad
		}
		if !arity(1, 1) {
			return tBad
		}
		s, isStr := strLit(x.Args[0])
		if !isStr || s == "" {
			c.errh("TYP02", x.Args[0].Start(), en.subj, "attr nhận tên thuộc tính dạng chuỗi", `vd: attr("khoi") == "P1"`)
			return tBad
		}
		c.pkg.noteAttr(s, id.Pos)
		return tStr
	case "abs":
		if !arity(1, 1) {
			return tBad
		}
		ts, ok := args()
		if !ok {
			return tBad
		}
		t, ok := sameNums(ts)
		if !ok {
			return tBad
		}
		return t
	case "min", "max", "mean", "clamp", "coalesce":
		lo, hi := 2, -1
		if id.Name == "mean" {
			lo = 1
		}
		if id.Name == "clamp" {
			lo, hi = 3, 3
		}
		if !arity(lo, hi) {
			return tBad
		}
		ts, ok := args()
		if !ok {
			return tBad
		}
		t, ok := sameNums(ts)
		if !ok {
			return tBad
		}
		return t
	case "tag":
		if !en.row {
			c.err("CTX01", id.Pos, en.subj, "tag(\"…\") là điều kiện trên một việc, chỉ dùng trong tasks.where(…)")
			return tBad
		}
		if !arity(1, 1) {
			return tBad
		}
		ts, ok := args()
		if !ok {
			return tBad
		}
		if ts[0].K != TStr {
			c.err("TYP01", x.Args[0].Start(), en.subj, "tag(…) nhận một chuỗi, vd tag(\"NQ57\")")
			return tBad
		}
		return tBool
	}
	if d, ok := c.pkg.names[id.Name]; ok {
		c.err("TYP02", id.Pos, en.subj, fmt.Sprintf("'%s' là %s, không gọi như hàm được", id.Name, kindOf(d)))
		return tBad
	}
	c.err("REF01", id.Pos, en.subj, fmt.Sprintf("không có hàm '%s'%s (có: %s)", id.Name, suggest(id.Name, sortedKeys(builtinFuncs)), strings.Join(sortedKeys(builtinFuncs), ", ")))
	return tBad
}

func arityText(min, max int) string {
	switch {
	case min == max:
		return fmt.Sprintf("đúng %d", min)
	case max < 0:
		return fmt.Sprintf("ít nhất %d", min)
	}
	return fmt.Sprintf("%d–%d", min, max)
}

func (c *checker) methodType(m *syntax.Ident, x *syntax.CallExpr, en *env) Type {
	row := en.sub(true)
	defer func() {
		if row.person {
			en.person = true
		}
	}()
	need := func(n int) bool {
		if len(x.Args) != n {
			c.err("TYP02", x.Lparen, en.subj, fmt.Sprintf("tasks.%s nhận đúng %d đối số, đang có %d", taskMethods[m.Name], n, len(x.Args)))
			return false
		}
		return true
	}
	switch m.Name {
	case "where":
		if !need(1) {
			return tBad
		}
		t := c.typeOf(x.Args[0], row)
		if t.K == TBad {
			return tBad
		}
		if t.K != TBool {
			c.err("TYP01", x.Args[0].Start(), en.subj, fmt.Sprintf("where(…) cần điều kiện đúng/sai, nhưng gặp %s", t))
			return tBad
		}
		return tTasks
	case "count":
		if !need(0) {
			return tBad
		}
		c.pkg.termDims[x.Lparen] = Dim{"task": 1}
		return num(Dim{"task": 1})
	case "sum", "mean", "min", "max":
		if !need(1) {
			return tBad
		}
		t := c.typeOf(x.Args[0], row)
		if t.K == TBad {
			return tBad
		}
		if t.K != TNum {
			c.err("TYP01", x.Args[0].Start(), en.subj, fmt.Sprintf("%s(…) cần biểu thức số trên mỗi việc, nhưng gặp %s", m.Name, t))
			return tBad
		}
		c.pkg.termDims[x.Lparen] = t.Dim
		return t
	}
	c.err("REF01", m.Pos, en.subj, fmt.Sprintf("tập việc không có phương thức '%s'%s (có: where, count, sum, mean, min, max)", m.Name, suggest(m.Name, sortedKeys(taskMethods))))
	return tBad
}

func (c *checker) binaryType(x *syntax.BinaryExpr, en *env) Type {
	l := c.typeOf(x.X, en)
	r := c.typeOf(x.Y, en)
	if l.K == TBad || r.K == TBad {
		return tBad
	}
	op := x.Op.String()
	switch x.Op {
	case syntax.ADD, syntax.SUB:
		if l.K != TNum || r.K != TNum {
			c.err("TYP01", x.OpPos, en.subj, fmt.Sprintf("phép '%s' cần hai số (đang là %s và %s)", op, l, r))
			return tBad
		}
		if !l.Dim.Equal(r.Dim) {
			c.errh("UNI01", x.OpPos, en.subj, fmt.Sprintf("không thể %s '%s' (%s) với '%s' (%s)", map[syntax.Kind]string{syntax.ADD: "cộng", syntax.SUB: "trừ"}[x.Op],
				syntax.ExprString(x.X), dimName(l.Dim), syntax.ExprString(x.Y), dimName(r.Dim)), unitHint(x, l, r))
			return tBad
		}
		return l
	case syntax.MUL, syntax.QUO:
		if l.K != TNum || r.K != TNum {
			c.err("TYP01", x.OpPos, en.subj, fmt.Sprintf("phép '%s' cần hai số (đang là %s và %s)", op, l, r))
			return tBad
		}
		sign := 1
		if x.Op == syntax.QUO {
			sign = -1
		}
		return num(l.Dim.mul(r.Dim, sign))
	case syntax.LSS, syntax.LEQ, syntax.GTR, syntax.GEQ:
		if l.K != TNum || r.K != TNum {
			c.err("TYP01", x.OpPos, en.subj, fmt.Sprintf("phép so sánh '%s' cần hai số (đang là %s và %s)", op, l, r))
			return tBad
		}
		if !l.Dim.Equal(r.Dim) {
			c.errh("UNI01", x.OpPos, en.subj, cmpMsg(x, l, r), unitHint(x, l, r))
			return tBad
		}
		return tBool
	case syntax.EQL, syntax.NEQ:
		if l.K != r.K || l.K == TTasks || l.K == TList {
			c.err("TYP01", x.OpPos, en.subj, fmt.Sprintf("không so sánh '%s' giữa %s và %s", op, l, r))
			return tBad
		}
		if l.K == TNum && !l.Dim.Equal(r.Dim) {
			c.errh("UNI01", x.OpPos, en.subj, cmpMsg(x, l, r), unitHint(x, l, r))
			return tBad
		}
		return tBool
	case syntax.IN:
		if r.K != TList {
			c.err("TYP01", x.OpPos, en.subj, fmt.Sprintf("vế phải của 'in' phải là danh sách [ … ], đang là %s", r))
			return tBad
		}
		if r.Elem != nil && (r.Elem.K != l.K || (l.K == TNum && !l.Dim.Equal(r.Elem.Dim))) {
			c.err("TYP01", x.OpPos, en.subj, fmt.Sprintf("'in': %s không cùng kiểu với phần tử danh sách (%s)", l, r.Elem))
			return tBad
		}
		return tBool
	case syntax.LAND, syntax.LOR:
		if l.K != TBool || r.K != TBool {
			c.err("TYP01", x.OpPos, en.subj, fmt.Sprintf("phép '%s' cần hai giá trị đúng/sai (đang là %s và %s)", op, l, r))
			return tBad
		}
		return tBool
	}
	return tBad
}

// ───────────────────────── giá trị hằng ─────────────────────────

type envConst struct {
	expect *Unit // đơn vị mặc định cho số trơn (ngưỡng, target…)
	subj   string
}

// constEval tính một biểu thức hằng (số, %, số kèm đơn vị, param, + - * /).
func (c *checker) constEval(e syntax.Expr, ce *envConst) (float64, Dim, bool) {
	subj := ""
	if ce != nil {
		subj = ce.subj
	}
	switch x := e.(type) {
	case *syntax.NumberLit:
		if x.Percent {
			return x.Value / 100, Dim{}, true
		}
		if x.Unit != nil {
			u, err := c.pkg.Units.FromExpr(x.Unit)
			if err != nil {
				c.err("SYN03", x.Unit.Pos, subj, err.Error())
				return 0, nil, false
			}
			return x.Value * u.Scale, u.Dim.clone(), true
		}
		if ce != nil && ce.expect != nil {
			w := *ce.expect
			if w.Dim.Dimensionless() && math.Abs(w.Scale-1) > 1e-12 {
				c.errh("UNI04", x.Pos, subj, fmt.Sprintf("số trơn %s mơ hồ với đơn vị %s (%s hay %s%%?)", x.Raw, w, x.Raw, x.Raw),
					"Ghi rõ phần trăm (vd 80%), hoặc khai báo unit = x nếu là bội số.")
				return 0, nil, false
			}
			return x.Value * w.Scale, w.Dim.clone(), true
		}
		return x.Value, Dim{}, true
	case *syntax.ParenExpr:
		return c.constEval(x.X, ce)
	case *syntax.UnaryExpr:
		if x.Op == syntax.SUB {
			v, d, ok := c.constEval(x.X, ce)
			return -v, d, ok
		}
	case *syntax.Ident, *syntax.SelectorExpr:
		if p, ok := c.resolve(x).(*Param); ok {
			p.used = true
			if p.Bool {
				c.err("TYP01", x.Start(), subj, fmt.Sprintf("param '%s' là tham số có/không (true | false), không dùng làm số", p.Name))
				return 0, nil, false
			}
			if p.Unit.Name == "" && p.Unit.Dim == nil {
				c.err("TYP03", x.Start(), subj, fmt.Sprintf("param '%s' chưa có giá trị (giá trị mặc định của param không được dùng param khác)", p.Name))
				return 0, nil, false
			}
			return p.Value, p.Unit.Dim.clone(), true
		}
	case *syntax.BinaryExpr:
		switch x.Op {
		case syntax.ADD, syntax.SUB, syntax.MUL, syntax.QUO:
			var inner *envConst
			if ce != nil && (x.Op == syntax.ADD || x.Op == syntax.SUB) {
				inner = ce
			} else if ce != nil {
				inner = &envConst{subj: subj}
			}
			a, da, ok1 := c.constEval(x.X, inner)
			b, db, ok2 := c.constEval(x.Y, inner)
			if !ok1 || !ok2 {
				return 0, nil, false
			}
			switch x.Op {
			case syntax.ADD, syntax.SUB:
				if !da.Equal(db) {
					c.err("UNI01", x.OpPos, subj, fmt.Sprintf("không thể %s %s với %s", map[syntax.Kind]string{syntax.ADD: "cộng", syntax.SUB: "trừ"}[x.Op], da, db))
					return 0, nil, false
				}
				if x.Op == syntax.ADD {
					return a + b, da, true
				}
				return a - b, da, true
			case syntax.MUL:
				return a * b, da.mul(db, 1), true
			case syntax.QUO:
				if b == 0 {
					c.err("TYP03", x.OpPos, subj, "chia cho 0")
					return 0, nil, false
				}
				return a / b, da.mul(db, -1), true
			}
		}
	}
	if id, ok := e.(*syntax.Ident); ok {
		if _, isUnit := c.pkg.Units.atom(id.Name); isUnit {
			c.errh("SYN03", id.Pos, subj, fmt.Sprintf("'%s' là tên đơn vị, không đứng một mình trong biểu thức", id.Name),
				"Đại lượng có đơn vị ghép viết trong ngoặc ngay sau số, vd 80000 (VND/employee), 5 (km/hour).")
			return 0, nil, false
		}
	}
	c.errh("TYP03", e.Start(), subj, fmt.Sprintf("'%s' không phải giá trị hằng", syntax.ExprString(e)), "Ở đây chỉ dùng số, %, số kèm đơn vị, param và + - * /.")
	return 0, nil, false
}

// ───────────────────────── gợi ý tên gần đúng ─────────────────────────

func suggest(name string, cands []string) string {
	best, bd := "", 1<<30
	for _, c := range cands {
		if c == name || c == "_" {
			continue
		}
		d := levenshtein(strings.ToLower(name), strings.ToLower(c))
		if d < bd {
			best, bd = c, d
		}
	}
	limit := 2
	if len([]rune(name)) > 6 {
		limit = 3
	}
	if best != "" && bd <= limit {
		return fmt.Sprintf(" — có phải ý là '%s'?", best)
	}
	return ""
}

func levenshtein(a, b string) int {
	ra, rb := []rune(a), []rune(b)
	prev := make([]int, len(rb)+1)
	for j := range prev {
		prev[j] = j
	}
	for i := 1; i <= len(ra); i++ {
		cur := make([]int, len(rb)+1)
		cur[0] = i
		for j := 1; j <= len(rb); j++ {
			cost := 1
			if ra[i-1] == rb[j-1] {
				cost = 0
			}
			cur[j] = min(prev[j]+1, cur[j-1]+1, prev[j-1]+cost)
		}
		prev = cur
	}
	return prev[len(rb)]
}

var _ = sort.Strings

func dimName(d Dim) string {
	if d.Dimensionless() {
		return "không đơn vị"
	}
	return d.String()
}

func cmpMsg(x *syntax.BinaryExpr, l, r Type) string {
	return fmt.Sprintf("không so sánh được '%s' (%s) với '%s' (%s)", syntax.ExprString(x.X), dimName(l.Dim), syntax.ExprString(x.Y), dimName(r.Dim))
}

// unitHint gợi ý cách sửa khi hai vế khác đơn vị; hay gặp nhất là quên ghi đơn vị cho số trơn.
func unitHint(x *syntax.BinaryExpr, l, r Type) string {
	bare := func(e syntax.Expr) (*syntax.NumberLit, bool) {
		for {
			p, ok := e.(*syntax.ParenExpr)
			if !ok {
				break
			}
			e = p.X
		}
		n, ok := e.(*syntax.NumberLit)
		return n, ok && n.Unit == nil && !n.Percent
	}
	if n, ok := bare(x.Y); ok && !l.Dim.Dimensionless() {
		return fmt.Sprintf("Số trơn không tự mang đơn vị; ghi rõ, vd %s %s.", n.Raw, exampleUnit(l.Dim))
	}
	if n, ok := bare(x.X); ok && !r.Dim.Dimensionless() {
		return fmt.Sprintf("Số trơn không tự mang đơn vị; ghi rõ, vd %s %s.", n.Raw, exampleUnit(r.Dim))
	}
	return "Hai vế phải cùng đơn vị (có thể khác bội số: hour với day được, hour với VND thì không)."
}

// exampleUnit chọn một tên đơn vị tiêu biểu cho một thứ nguyên (để gợi ý).
func exampleUnit(d Dim) string {
	for _, name := range []string{"day", "hour", "VND", "km", "m2", "kg", "kWh", "task"} {
		if u, ok := builtinUnits[name]; ok && u.Dim.Equal(d) {
			return name
		}
	}
	var names []string
	for name, u := range builtinUnits {
		if u.Dim.Equal(d) {
			names = append(names, name)
		}
	}
	if len(names) > 0 {
		sort.Strings(names)
		return names[0]
	}
	return d.String()
}
