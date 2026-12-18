package kpil

import (
	"fmt"
	"math"
	"slices"
	"strings"

	"kpil/syntax"
)

// Value là giá trị lúc chạy.
type Value struct {
	M bool // thiếu (chỉ có trong score của part: KPI chưa có điểm)
	K TK
	N float64
	B bool
	S string
	T []*Task
	L []Value
}

// undef: không tính được (thiếu số liệu, chia cho 0, tập việc rỗng…).
type undef struct {
	code string // DAT02 thiếu số liệu | DAT03 không tính được | DAT04 thiếu minh chứng | DAT01 số liệu sai
	msg  string
	pos  syntax.Pos
	ref  *Ref // thứ thiếu / sai (SPEC §13.1); nil nếu không chỉ được
}

func newUndef(code, msg string, pos syntax.Pos) *undef { return &undef{code: code, msg: msg, pos: pos} }

func (u *undef) with(r *Ref) *undef { u.ref = r; return u }

// forKPI: bản sao của u có ghi KPI đang chấm vào ref (không sửa bản đã nhớ trong memo).
func (u *undef) forKPI(name, title string) *undef {
	if u == nil || u.ref == nil {
		return u
	}
	r := *u.ref
	if r.KPI == "" {
		r.KPI, r.KPITitle = name, title
	}
	c := *u
	c.ref = &r
	return &c
}

func measureRef(m *Measure, field string) *Ref {
	return &Ref{Kind: "measure", Name: m.Name, Title: m.Title, Field: field}
}

// divisorRef: mẫu số bằng 0 là gì — tập việc, một measure (số thực tế hay kế hoạch), hay biểu thức khác.
func (e *evaluator) divisorRef(y syntax.Expr, c *ectx) *Ref {
	for {
		p, ok := y.(*syntax.ParenExpr)
		if !ok {
			break
		}
		y = p.X
	}
	if call, ok := y.(*syntax.CallExpr); ok {
		if id, ok := call.Fun.(*syntax.Ident); ok && (id.Name == "plan" || id.Name == "prev") && len(call.Args) == 1 {
			if m, ok := e.lookup(call.Args[0], c).(*Measure); ok {
				return measureRef(m, id.Name)
			}
		}
		if sel, ok := call.Fun.(*syntax.SelectorExpr); ok {
			switch sel.Sel.Name {
			case "count", "sum", "mean", "min", "max":
				return &Ref{Kind: "tasks"}
			}
		}
	}
	if m, ok := e.lookup(y, c).(*Measure); ok {
		return measureRef(m, "actual")
	}
	return &Ref{Kind: "expr", Name: syntax.ExprString(y)}
}

func (u *undef) Error() string { return u.msg }

// subject: đối tượng đang được đánh giá (tổ chức hoặc một người).
type subject struct {
	id     string // "org" hoặc id người
	person *Person
	tasks  []*Task
}

type evaluator struct {
	pkg    *Package
	data   *Data
	d      *Diags
	memoM  map[string]map[*Measure]memoV
	memoK  map[string]map[*KPI]memoV
	people map[string]*Person
	evidOK map[string]bool
	trace  *[]TaskSet // khác nil: ghi lại các tập việc đã tính (Explain)
}

// record: ghi một tập việc vào vết (mỗi biểu thức một lần).
func (e *evaluator) record(expr string, ts []*Task) {
	for _, s := range *e.trace {
		if s.Expr == expr {
			return
		}
	}
	codes := make([]string, 0, len(ts))
	for _, t := range ts {
		codes = append(codes, t.Code)
	}
	*e.trace = append(*e.trace, TaskSet{Expr: expr, Tasks: codes})
}

type memoV struct {
	v   float64
	err *undef
}

type ectx struct {
	pkg    *Package // gói của biểu thức đang tính (gói chính hoặc gói chuẩn)
	sub    *subject
	row    *Task
	kpi    *KPI
	value  float64
	target *float64
	part   map[string]*float64 // điểm các KPI trong part
	sel    bool                // đang tính điều kiện for của template
}

func newEvaluator(pkg *Package, data *Data, d *Diags) *evaluator {
	e := &evaluator{pkg: pkg, data: data, d: d, memoM: map[string]map[*Measure]memoV{}, memoK: map[string]map[*KPI]memoV{},
		people: map[string]*Person{}, evidOK: map[string]bool{}}
	for _, p := range data.People {
		e.people[p.ID] = p
	}
	return e
}

func (e *evaluator) lookup(x syntax.Expr, c *ectx) any {
	pkg := e.pkg
	if c != nil && c.pkg != nil {
		pkg = c.pkg
	}
	switch v := x.(type) {
	case *syntax.Ident:
		return pkg.names[v.Name]
	case *syntax.SelectorExpr:
		if id, ok := v.X.(*syntax.Ident); ok {
			if p, ok := pkg.Imports[id.Name]; ok {
				return p.names[v.Sel.Name]
			}
		}
	}
	return nil
}

func numV(v float64) Value { return Value{K: TNum, N: v} }
func boolV(b bool) Value   { return Value{K: TBool, B: b} }

// eval tính một biểu thức đã qua kiểm tra kiểu.
func (e *evaluator) eval(x syntax.Expr, c *ectx) (Value, *undef) {
	switch n := x.(type) {
	case *syntax.NumberLit:
		if n.Percent {
			return numV(n.Value / 100), nil
		}
		if n.Unit != nil {
			u, _ := e.units(c).FromExpr(n.Unit)
			return numV(n.Value * u.Scale), nil
		}
		return numV(n.Value), nil
	case *syntax.StringLit:
		return Value{K: TStr, S: n.Value}, nil
	case *syntax.BoolLit:
		return boolV(n.Value), nil
	case *syntax.ParenExpr:
		return e.eval(n.X, c)
	case *syntax.ListLit:
		var out []Value
		for _, el := range n.Elems {
			v, err := e.eval(el, c)
			if err != nil {
				return Value{}, err
			}
			out = append(out, v)
		}
		return Value{K: TList, L: out}, nil
	case *syntax.Ident:
		return e.ident(n, c)
	case *syntax.SelectorExpr:
		return e.decl(e.lookup(n, c), n, c)
	case *syntax.UnaryExpr:
		v, err := e.eval(n.X, c)
		if err != nil || v.M {
			return v, err
		}
		if n.Op == syntax.SUB {
			return numV(-v.N), nil
		}
		return boolV(!v.B), nil
	case *syntax.BinaryExpr:
		return e.binary(n, c)
	case *syntax.CallExpr:
		return e.call(n, c)
	}
	return Value{}, newUndef("DAT03", "biểu thức không tính được", x.Start())
}

func (e *evaluator) ident(n *syntax.Ident, c *ectx) (Value, *undef) {
	if c.row != nil {
		if v, ok := e.taskField(c.row, n.Name, c.sub); ok {
			return v, nil
		}
	}
	switch n.Name {
	case "tasks":
		if c.row == nil {
			return Value{K: TTasks, T: c.sub.tasks}, nil
		}
	case "value":
		if c.kpi != nil {
			return numV(c.value), nil
		}
	case "target":
		if c.kpi != nil && c.target != nil {
			return numV(*c.target), nil
		}
	}
	if c.part != nil {
		if s, ok := c.part[n.Name]; ok {
			if s == nil {
				return Value{K: TNum, M: true}, nil
			}
			return numV(*s), nil
		}
	}
	if c.sel && c.sub != nil && c.sub.person != nil {
		switch n.Name {
		case "id":
			return Value{K: TStr, S: c.sub.person.ID}, nil
		case "name":
			return Value{K: TStr, S: c.sub.person.Name}, nil
		case "title":
			return Value{K: TStr, S: c.sub.person.Title}, nil
		case "unit":
			return Value{K: TStr, S: c.sub.person.Unit}, nil
		case "scope":
			return Value{K: TStr, S: c.sub.person.Scope}, nil
		case "kind":
			return Value{K: TStr, S: c.sub.person.Kind}, nil
		}
	}
	return e.decl(e.lookup(n, c), n, c)
}

func (e *evaluator) units(c *ectx) *UnitTable {
	if c != nil && c.pkg != nil {
		return c.pkg.Units
	}
	return e.pkg.Units
}

func (e *evaluator) decl(d any, at syntax.Expr, c *ectx) (Value, *undef) {
	switch v := d.(type) {
	case *Param:
		if v.Bool {
			return boolV(v.BoolValue), nil
		}
		return numV(v.Value), nil
	case *Measure:
		x, err := e.measure(v, c.sub, "actual")
		return numV(x), err
	case *KPI:
		x, err := e.kpiValue(v, c.sub)
		return numV(x), err
	}
	return Value{}, newUndef("DAT03", fmt.Sprintf("'%s' không tính được", syntax.ExprString(at)), at.Start())
}

func (e *evaluator) taskField(t *Task, name string, s *subject) (Value, bool) {
	asOf := e.data.AsOf.Time
	done := t.Status == "done"
	switch name {
	case "done":
		return boolV(done), true
	case "open":
		return boolV(!done && t.Status != "cancelled"), true
	case "cancelled":
		return boolV(t.Status == "cancelled"), true
	case "paused":
		return boolV(t.Status == "paused"), true
	case "onTime":
		return boolV(done && t.Due != nil && t.Done != nil && !t.Done.After(t.Due.Time)), true
	case "late":
		return boolV(done && t.Due != nil && t.Done != nil && t.Done.After(t.Due.Time)), true
	case "overdue":
		return boolV(!done && t.Status != "cancelled" && t.Due != nil && t.Due.Before(asOf)), true
	case "key":
		return boolV(t.Key), true
	case "tagged":
		return boolV(len(t.Tags) > 0), true
	case "proof":
		return boolV(t.Proof), true
	case "type":
		return Value{K: TStr, S: t.Type}, true
	case "group":
		return Value{K: TStr, S: t.Group}, true
	case "unit":
		return Value{K: TStr, S: t.Unit}, true
	case "status":
		return Value{K: TStr, S: t.Status}, true
	case "code":
		return Value{K: TStr, S: t.Code}, true
	case "errors":
		return numV(t.Errors), true
	case "delays":
		return numV(t.Delays), true
	case "weight":
		if t.Weight == nil {
			return numV(1), true
		}
		return numV(*t.Weight), true
	case "daysLate":
		days := 0.0
		if t.Due != nil {
			end := asOf
			if done && t.Done != nil {
				end = t.Done.Time
			}
			days = math.Max(0, end.Sub(t.Due.Time).Hours()/24)
		}
		return numV(days * 86400), true
	case "isOwner", "isParticipant", "isManaged":
		p := s.person
		if p == nil {
			return boolV(false), true
		}
		switch name {
		case "isOwner":
			return boolV(t.Owner == p.ID), true
		case "isParticipant":
			return boolV(t.Owner == p.ID || slices.Contains(t.People, p.ID) || t.PCT == p.ID), true
		default:
			switch p.Scope {
			case "all":
				return boolV(true), true
			case "unit":
				return boolV(p.Unit != "" && t.Unit == p.Unit), true
			case "pct":
				return boolV(t.PCT == p.ID), true
			}
			return boolV(false), true
		}
	}
	return Value{}, false
}

func (e *evaluator) binary(n *syntax.BinaryExpr, c *ectx) (Value, *undef) {
	// && || ngắn mạch
	if n.Op == syntax.LAND || n.Op == syntax.LOR {
		l, err := e.eval(n.X, c)
		if err != nil {
			return l, err
		}
		if n.Op == syntax.LAND && !l.B {
			return boolV(false), nil
		}
		if n.Op == syntax.LOR && l.B {
			return boolV(true), nil
		}
		return e.eval(n.Y, c)
	}
	l, err := e.eval(n.X, c)
	if err != nil {
		return l, err
	}
	r, err := e.eval(n.Y, c)
	if err != nil {
		return r, err
	}
	if l.M || r.M {
		return Value{K: TNum, M: true}, nil
	}
	switch n.Op {
	case syntax.ADD:
		return numV(l.N + r.N), nil
	case syntax.SUB:
		return numV(l.N - r.N), nil
	case syntax.MUL:
		return numV(l.N * r.N), nil
	case syntax.QUO:
		if r.N == 0 {
			return Value{}, newUndef("DAT03", fmt.Sprintf("chia cho 0 ('%s' bằng 0)", syntax.ExprString(n.Y)), n.OpPos).with(e.divisorRef(n.Y, c))
		}
		return numV(l.N / r.N), nil
	case syntax.LSS:
		return boolV(l.N < r.N), nil
	case syntax.LEQ:
		return boolV(l.N <= r.N), nil
	case syntax.GTR:
		return boolV(l.N > r.N), nil
	case syntax.GEQ:
		return boolV(l.N >= r.N), nil
	case syntax.EQL, syntax.NEQ:
		eq := false
		switch l.K {
		case TNum:
			eq = math.Abs(l.N-r.N) < 1e-12
		case TStr:
			eq = l.S == r.S
		case TBool:
			eq = l.B == r.B
		}
		if n.Op == syntax.NEQ {
			eq = !eq
		}
		return boolV(eq), nil
	case syntax.IN:
		for _, x := range r.L {
			if (l.K == TStr && x.S == l.S) || (l.K == TNum && math.Abs(x.N-l.N) < 1e-12) {
				return boolV(true), nil
			}
		}
		return boolV(false), nil
	}
	return Value{}, newUndef("DAT03", "phép tính không hỗ trợ", n.OpPos)
}

func (e *evaluator) call(n *syntax.CallExpr, c *ectx) (Value, *undef) {
	if sel, ok := n.Fun.(*syntax.SelectorExpr); ok && e.lookup(sel, c) == nil {
		set, err := e.eval(sel.X, c)
		if err != nil {
			return set, err
		}
		if e.trace != nil && sel.Sel.Name != "where" {
			if id, ok := sel.X.(*syntax.Ident); ok && id.Name == "tasks" {
				e.record("tasks", set.T)
			}
		}
		v, err := e.method(sel.Sel.Name, set.T, n, c)
		if e.trace != nil && sel.Sel.Name == "where" && err == nil {
			e.record(syntax.ExprString(sel.X)+".where("+syntax.ExprString(n.Args[0])+")", v.T)
		}
		return v, err
	}
	id := n.Fun.(*syntax.Ident)
	switch id.Name {
	case "plan", "prev":
		m := e.lookup(n.Args[0], c).(*Measure)
		v, err := e.measure(m, c.sub, id.Name)
		return numV(v), err
	case "attr":
		v, err := e.eval(n.Args[0], c)
		if err != nil {
			return v, err
		}
		return Value{K: TStr, S: c.sub.person.Attrs[v.S]}, nil
	case "tag":
		v, err := e.eval(n.Args[0], c)
		if err != nil {
			return v, err
		}
		return boolV(slices.Contains(c.row.Tags, v.S)), nil
	}
	if id.Name == "if" {
		cv, err := e.eval(n.Args[0], c)
		if err != nil {
			return cv, err
		}
		if cv.B {
			return e.eval(n.Args[1], c)
		}
		return e.eval(n.Args[2], c)
	}
	if id.Name == "coalesce" {
		for i, a := range n.Args {
			v, err := e.eval(a, c)
			if err != nil {
				if (err.code == "DAT02" || err.code == "DAT03") && i < len(n.Args)-1 {
					continue
				}
				return v, err
			}
			if !v.M {
				return v, nil
			}
		}
		return Value{K: TNum, M: true}, nil
	}
	var xs []float64
	for _, a := range n.Args {
		v, err := e.eval(a, c)
		if err != nil {
			return v, err
		}
		if v.M {
			if id.Name == "mean" || id.Name == "min" || id.Name == "max" {
				continue // KPI chưa có điểm: không tính vào
			}
			return Value{K: TNum, M: true}, nil
		}
		xs = append(xs, v.N)
	}
	if len(xs) == 0 {
		return Value{K: TNum, M: true}, nil
	}
	switch id.Name {
	case "abs":
		return numV(math.Abs(xs[0])), nil
	case "min":
		return numV(slices.Min(xs)), nil
	case "max":
		return numV(slices.Max(xs)), nil
	case "mean":
		s := 0.0
		for _, x := range xs {
			s += x
		}
		return numV(s / float64(len(xs))), nil
	case "clamp":
		return numV(math.Max(xs[1], math.Min(xs[2], xs[0]))), nil
	}
	return Value{}, newUndef("DAT03", "hàm không hỗ trợ: "+id.Name, id.Pos)
}

func (e *evaluator) method(name string, ts []*Task, n *syntax.CallExpr, c *ectx) (Value, *undef) {
	rowCtx := func(t *Task) *ectx { cc := *c; cc.row = t; return &cc }
	switch name {
	case "where":
		var out []*Task
		for _, t := range ts {
			v, err := e.eval(n.Args[0], rowCtx(t))
			if err != nil {
				return v, err
			}
			if v.B {
				out = append(out, t)
			}
		}
		return Value{K: TTasks, T: out}, nil
	case "count":
		return numV(float64(len(ts))), nil
	}
	if len(ts) == 0 && name != "sum" {
		return Value{}, newUndef("DAT03", fmt.Sprintf("tập việc rỗng nên không có %s", name), n.Lparen).with(&Ref{Kind: "tasks"})
	}
	var xs []float64
	for _, t := range ts {
		v, err := e.eval(n.Args[0], rowCtx(t))
		if err != nil {
			return v, err
		}
		xs = append(xs, v.N)
	}
	switch name {
	case "sum":
		s := 0.0
		for _, x := range xs {
			s += x
		}
		return numV(s), nil
	case "mean":
		s := 0.0
		for _, x := range xs {
			s += x
		}
		return numV(s / float64(len(xs))), nil
	case "min":
		return numV(slices.Min(xs)), nil
	case "max":
		return numV(slices.Max(xs)), nil
	}
	return Value{}, newUndef("DAT03", "phương thức không hỗ trợ: "+name, n.Lparen)
}

// measure: giá trị của một measure cho đối tượng (field: actual | plan | prev).
func (e *evaluator) measure(m *Measure, s *subject, field string) (float64, *undef) {
	if m.From != nil {
		if field != "actual" {
			return 0, newUndef("DAT03", "measure tính từ việc không có "+field, m.Pos)
		}
		if mm, ok := e.memoM[s.id][m]; ok {
			return mm.v, mm.err
		}
		v, err := e.eval(m.From, &ectx{sub: s, pkg: m.owner})
		if e.memoM[s.id] == nil {
			e.memoM[s.id] = map[*Measure]memoV{}
		}
		e.memoM[s.id][m] = memoV{v.N, err}
		return v.N, err
	}
	var mv *MValue
	where, key := "measures", m.Name
	if m.Feed != "" {
		// v4: số do chương trình nhúng gửi trong feeds (§17.3)
		where, key = "feeds", m.Feed
		mv = e.data.Feeds[m.Feed]
	} else if m.Scope == "person" {
		if s.person == nil {
			return 0, newUndef("DAT03", fmt.Sprintf("measure '%s' là số của từng người, không có cho tổ chức", m.Name), m.Pos)
		}
		mv = e.data.PersonMeasures[s.person.ID][m.Name]
		where = "person_measures." + s.person.ID
	} else {
		mv = e.data.Measures[m.Name]
	}
	lbl := map[string]string{"actual": "thực tế", "plan": "kế hoạch", "prev": "kỳ trước"}[field]
	if mv == nil {
		return 0, newUndef("DAT02", fmt.Sprintf("thiếu số liệu %s của measure '%s' (%s.%s)", lbl, m.Name, where, key), m.Pos).with(measureRef(m, field))
	}
	if len(mv.Periods) > 0 && field != "prev" {
		return e.measurePeriods(m, mv, field, where, key, lbl)
	}
	if m.Evidence == "required" && mv.Evidence == "" {
		key := where + "." + key
		return 0, newUndef("DAT04", fmt.Sprintf("measure '%s' bắt buộc có minh chứng nhưng %s chưa có evidence", m.Name, key), e.data.pos(mv.Line)).with(measureRef(m, field))
	}
	var q *Q
	switch field {
	case "actual":
		q = mv.Actual
	case "plan":
		q = mv.Plan
	case "prev":
		q = mv.Prev
	}
	if q == nil {
		return 0, newUndef("DAT02", fmt.Sprintf("thiếu số liệu %s của measure '%s' (%s.%s.%s)", lbl, m.Name, where, key, field), e.data.pos(mv.Line)).with(measureRef(m, field))
	}
	v, msg := e.pkg.Units.quantity(q.Raw, m.Unit)
	if msg != "" {
		return 0, newUndef("DAT01", fmt.Sprintf("measure '%s' (%s): %s", m.Name, field, msg), e.data.pos(q.Line)).with(measureRef(m, field))
	}
	return v, nil
}

// measurePeriods: số của measure nhập tay ghi theo từng kỳ con (periods), gộp theo agg:
// last = kỳ cuối danh sách, sum = cộng, mean = trung bình, min/max. Kỳ thiếu số của field thì bỏ qua;
// measure evidence = required thì mọi kỳ được dùng phải có minh chứng.
func (e *evaluator) measurePeriods(m *Measure, mv *MValue, field, where, key, lbl string) (float64, *undef) {
	var use []*PeriodValue
	for _, pv := range mv.Periods {
		if (field == "plan" && pv.Plan != nil) || (field != "plan" && pv.Actual != nil) {
			use = append(use, pv)
		}
	}
	if m.Agg == "last" && len(use) > 1 {
		use = use[len(use)-1:]
	}
	var xs []float64
	for _, pv := range use {
		q := pv.Actual
		if field == "plan" {
			q = pv.Plan
		}
		if m.Evidence == "required" && pv.Evidence == "" {
			r := measureRef(m, field)
			r.Period = pv.Period
			return 0, newUndef("DAT04", fmt.Sprintf("measure '%s' bắt buộc có minh chứng nhưng kỳ %s (%s.%s.periods) chưa có evidence", m.Name, pv.Period, where, key), e.data.pos(pv.Line)).with(r)
		}
		v, msg := e.pkg.Units.quantity(q.Raw, m.Unit)
		if msg != "" {
			r := measureRef(m, field)
			r.Period = pv.Period
			return 0, newUndef("DAT01", fmt.Sprintf("measure '%s' kỳ %s (%s): %s", m.Name, pv.Period, field, msg), e.data.pos(q.Line)).with(r)
		}
		xs = append(xs, v)
	}
	if len(xs) == 0 {
		return 0, newUndef("DAT02", fmt.Sprintf("thiếu số liệu %s của measure '%s' (%s.%s.periods)", lbl, m.Name, where, key), e.data.pos(mv.Line)).with(measureRef(m, field))
	}
	switch m.Agg {
	case "sum", "mean":
		t := 0.0
		for _, x := range xs {
			t += x
		}
		if m.Agg == "mean" {
			t /= float64(len(xs))
		}
		return t, nil
	case "min":
		return slices.Min(xs), nil
	case "max":
		return slices.Max(xs), nil
	}
	return xs[len(xs)-1], nil
}

func (e *evaluator) kpiValue(k *KPI, s *subject) (float64, *undef) {
	if mm, ok := e.memoK[s.id][k]; ok {
		return mm.v, mm.err
	}
	v, err := e.eval(k.Formula, &ectx{sub: s, pkg: k.owner})
	if e.memoK[s.id] == nil {
		e.memoK[s.id] = map[*KPI]memoV{}
	}
	e.memoK[s.id][k] = memoV{v.N, err}
	return v.N, err
}

// reviewScore: điểm chấm tay = Σ tỷ lệ × điểm của từng bên.
func (e *evaluator) reviewScore(r *Review, s *subject, item, title string, pos syntax.Pos) (float64, *undef) {
	ref := func(f string) *Ref { return &Ref{Kind: "review", Name: item, Title: title, Field: f} }
	got := e.data.Reviews[s.id][item]
	total := 0.0
	var missing []string
	for _, role := range r.Roles {
		q, ok := got[role]
		if !ok {
			missing = append(missing, role)
			continue
		}
		v, msg := e.pkg.Units.quantity(q.Raw, builtinUnits["pct"])
		if msg != "" {
			return 0, newUndef("DAT01", fmt.Sprintf("điểm %s của '%s': %s", role, item, msg), e.data.pos(q.Line)).with(ref(role))
		}
		if v < 0 || v > 1.2+eps {
			return 0, newUndef("DAT01", fmt.Sprintf("điểm %s của '%s' = %s nằm ngoài 0%%–120%%", role, item, q.Raw), e.data.pos(q.Line)).with(ref(role))
		}
		total += r.Weights[role] * v
	}
	if len(missing) > 0 {
		return 0, newUndef("DAT02", fmt.Sprintf("chưa có điểm đánh giá %s cho '%s' (reviews.%s.%s)", strings.Join(missing, ", "), item, s.id, item), pos).with(ref(strings.Join(missing, ", ")))
	}
	return total, nil
}
