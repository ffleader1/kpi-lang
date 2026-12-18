package kpil

import (
	"fmt"
	"math"
	"sort"
	"strings"

	"kpil/syntax"
)

// ItemResult: kết quả một KPI trong part.
type ItemResult struct {
	KPI    string   `json:"kpi" yaml:"kpi"`
	Title  string   `json:"title,omitempty" yaml:"title,omitempty"`
	Mode   string   `json:"mode" yaml:"mode"`
	Value  *float64 `json:"value,omitempty" yaml:"value,omitempty"` // theo đơn vị hiển thị
	Unit   string   `json:"unit,omitempty" yaml:"unit,omitempty"`
	Level  int      `json:"level,omitempty" yaml:"level,omitempty"`
	Score  *float64 `json:"score,omitempty" yaml:"score,omitempty"` // 0..1.2
	Weight float64  `json:"weight" yaml:"weight"`
	Note   string   `json:"note,omitempty" yaml:"note,omitempty"`
	// NoteRef (v3): Note nói về cái gì (như Diagnostic.Ref, SPEC §13.1)
	NoteRef *Ref `json:"note_ref,omitempty" yaml:"note_ref,omitempty"`
	// Terms: các số thành phần của công thức (tử số, mẫu số, measure, kế hoạch…), theo thứ tự trong công thức.
	Terms []Term `json:"terms,omitempty" yaml:"terms,omitempty"`
	// Threshold: ngưỡng ngay dưới và ngay trên giá trị (chỉ KPI chấm theo levels).
	Threshold *Threshold `json:"threshold,omitempty" yaml:"threshold,omitempty"`
}

// Term: một số thành phần của công thức, theo đơn vị hiển thị (task = số việc; thời gian = ngày).
type Term struct {
	Label string   `json:"label" yaml:"label"`
	Value *float64 `json:"value,omitempty" yaml:"value,omitempty"`
	Unit  string   `json:"unit,omitempty" yaml:"unit,omitempty"`
}

// Threshold: ngưỡng gần nhất dưới (≤) và trên (>) giá trị KPI, theo đơn vị hiển thị.
type Threshold struct {
	Below *ThresholdMark `json:"below,omitempty" yaml:"below,omitempty"`
	Above *ThresholdMark `json:"above,omitempty" yaml:"above,omitempty"`
}

// ThresholdMark: một ngưỡng và tên mức mà ngưỡng đó mở ra (theo chiều tích cực của KPI).
type ThresholdMark struct {
	Value     float64 `json:"value" yaml:"value"`
	LevelName string  `json:"level_name" yaml:"level_name"`
}

// WatchResult: một chỉ báo theo dõi (không tính điểm).
type WatchResult struct {
	KPI   string   `json:"kpi" yaml:"kpi"`
	Title string   `json:"title,omitempty" yaml:"title,omitempty"`
	Value *float64 `json:"value,omitempty" yaml:"value,omitempty"`
	Unit  string   `json:"unit,omitempty" yaml:"unit,omitempty"`
	Note  string   `json:"note,omitempty" yaml:"note,omitempty"`
	// NoteRef (v3): Note nói về cái gì (SPEC §13.1)
	NoteRef *Ref `json:"note_ref,omitempty" yaml:"note_ref,omitempty"`
}

type PartResult struct {
	Name   string       `json:"name" yaml:"name"`
	Title  string       `json:"title,omitempty" yaml:"title,omitempty"`
	Weight float64      `json:"weight" yaml:"weight"`
	Score  *float64     `json:"score,omitempty" yaml:"score,omitempty"`
	Mode   string       `json:"mode" yaml:"mode"` // kpis | score | review
	Items  []ItemResult `json:"items,omitempty" yaml:"items,omitempty"`
	Note   string       `json:"note,omitempty" yaml:"note,omitempty"`
	// NoteRef (v3): Note nói về cái gì (SPEC §13.1)
	NoteRef *Ref `json:"note_ref,omitempty" yaml:"note_ref,omitempty"`
}

type EvalResult struct {
	Subject    string        `json:"subject" yaml:"subject"` // "org" hoặc id người
	Name       string        `json:"name" yaml:"name"`
	Title      string        `json:"title,omitempty" yaml:"title,omitempty"`
	Unit       string        `json:"unit,omitempty" yaml:"unit,omitempty"`
	Template   string        `json:"template" yaml:"template"`
	Score      *float64      `json:"score,omitempty" yaml:"score,omitempty"`
	Coverage   float64       `json:"coverage" yaml:"coverage"`
	Grade      string        `json:"grade,omitempty" yaml:"grade,omitempty"`
	CappedFrom string        `json:"capped_from,omitempty" yaml:"capped_from,omitempty"`
	Parts      []PartResult  `json:"parts" yaml:"parts"`
	Watch      []WatchResult `json:"watch,omitempty" yaml:"watch,omitempty"`
}

// Report: kết quả chấm điểm một kỳ.
type Report struct {
	Package string        `json:"package" yaml:"package"`
	Period  string        `json:"period" yaml:"period"`
	Params  []ParamValue  `json:"params,omitempty" yaml:"params,omitempty"`
	Org     *EvalResult   `json:"org,omitempty" yaml:"org,omitempty"`
	People  []*EvalResult `json:"people" yaml:"people"`
}

type ParamValue struct {
	Name       string `json:"name" yaml:"name"`
	Value      string `json:"value" yaml:"value"`
	Overridden bool   `json:"overridden,omitempty" yaml:"overridden,omitempty"`
}

func fp(v float64) *float64 { return &v }

// reportParams: tham số đã dùng (SPEC §9): của gói chính, rồi của các gói chuẩn đã import,
// tên kèm bí danh gói ("nd335.mucTruMoiLoi"), theo thứ tự bí danh.
func reportParams(pkg *Package) []ParamValue {
	var out []ParamValue
	for _, p := range pkg.Params {
		out = append(out, ParamValue{p.Name, p.Raw, p.Overridden})
	}
	aliases := make([]string, 0, len(pkg.Imports))
	for a := range pkg.Imports {
		aliases = append(aliases, a)
	}
	sort.Strings(aliases)
	for _, a := range aliases {
		for _, p := range pkg.Imports[a].Params {
			out = append(out, ParamValue{a + "." + p.Name, p.Raw, p.Overridden})
		}
	}
	return out
}

// Score chấm toàn bộ: org và từng người theo template khớp.
func Score(pkg *Package, data *Data) (*Report, *Diags) {
	d := &Diags{policy: pkg.Policy}
	e := newEvaluator(pkg, data, d)
	r := &Report{Package: pkg.Name, Period: data.Period.From.Format("2006-01-02") + " → " + data.Period.To.Format("2006-01-02")}
	r.Params = reportParams(pkg)
	tasks := data.tasksInPeriod()
	e.checkData()
	if pkg.Org != nil {
		r.Org = e.evaluate(pkg.Org, &subject{id: "org", tasks: tasks})
	}
	for _, p := range data.People {
		if len(pkg.Templates) == 0 {
			break // bộ KPI không có KPI cá nhân
		}
		var match []*Eval
		for _, t := range pkg.Templates {
			v, err := e.eval(t.Selector, &ectx{sub: &subject{id: p.ID, person: p}, sel: true, pkg: t.owner()})
			if err == nil && v.B {
				match = append(match, t)
			}
		}
		if len(match) != 1 {
			if len(match) == 0 {
				d.add("TPL02", syntax.Pos{File: data.File}, p.ID, fmt.Sprintf("%s (%s) không khớp template nào nên không được chấm", p.Name, p.Title), "")
			} else {
				var names []string
				for _, m := range match {
					names = append(names, m.Name)
				}
				d.add("TPL02", syntax.Pos{File: data.File}, p.ID, fmt.Sprintf("%s khớp nhiều template (%s)", p.Name, strings.Join(names, ", ")), "")
			}
			continue
		}
		res := e.evaluate(match[0], &subject{id: p.ID, person: p, tasks: tasks})
		res.Title, res.Unit = p.Title, p.Unit
		if match[0].CappedBy == "org" && r.Org != nil && r.Org.Grade != "" && res.Grade != "" && match[0].Grading == pkg.Org.Grading {
			g := match[0].Grading
			if g.Rank(res.Grade) > g.Rank(r.Org.Grade) {
				res.CappedFrom = res.Grade
				res.Grade = r.Org.Grade
				d.add("CAP01", match[0].Pos, p.ID, fmt.Sprintf("%s: '%s' hạ xuống '%s' vì không được cao hơn xếp loại của tổ chức", p.Name, res.CappedFrom, res.Grade), "")
			}
		}
		r.People = append(r.People, res)
	}
	e.quota(r)
	return r, d
}

func (e *evaluator) checkData() {
	pos := syntax.Pos{File: e.data.File}
	// ref (§13.1): việc / người / measure mà chẩn đoán nói tới.
	task := func(t *Task, field string) *Ref { return &Ref{Kind: "task", Name: t.Code, Title: t.Name, Field: field} }
	person := func(id, name, field string) *Ref { return &Ref{Kind: "person", Name: id, Title: name, Field: field} }
	for _, name := range sortedKeys(e.data.Measures) {
		m, ok := e.pkg.names[name].(*Measure)
		if !ok {
			e.d.addRef("DAT05", pos, "measures", fmt.Sprintf("'%s' không phải measure nào trong bộ KPI", name), "",
				&Ref{Kind: "measure", Name: name, Field: "unknown"})
		} else if m.Feed != "" {
			e.d.addRef("DAT05", pos, "measures", fmt.Sprintf("measure '%s' lấy số từ feed(%q), số nhập tay bị bỏ qua", name, m.Feed), "",
				&Ref{Kind: "measure", Name: name, Title: m.Title, Field: "computed"})
		} else if !m.Input {
			e.d.addRef("DAT05", pos, "measures", fmt.Sprintf("measure '%s' được tính tự động từ việc, số nhập tay bị bỏ qua", name), "",
				&Ref{Kind: "measure", Name: name, Title: m.Title, Field: "computed"})
		} else if m.Scope == "person" {
			e.d.addRef("DAT05", pos, "measures", fmt.Sprintf("measure '%s' là số của từng người, phải ghi trong person_measures", name), "",
				&Ref{Kind: "measure", Name: name, Title: m.Title, Field: "person"})
		}
	}
	for _, pid := range sortedKeys(e.data.PersonMeasures) {
		if e.people[pid] == nil {
			e.d.addRef("DAT05", pos, "person_measures", fmt.Sprintf("không có người '%s' trong people", pid), "", person(pid, "", "person_measures"))
		}
	}
	for _, sid := range sortedKeys(e.data.Reviews) {
		if sid != "org" && e.people[sid] == nil {
			e.d.addRef("DAT05", pos, "reviews", fmt.Sprintf("không có người '%s' trong people", sid), "", person(sid, "", "reviews"))
		}
	}
	seen := map[string]bool{}
	for _, p := range e.data.People {
		if seen[p.ID] {
			e.d.addRef("DAT01", pos, "people", fmt.Sprintf("id '%s' xuất hiện hai lần", p.ID), "", person(p.ID, p.Name, "id"))
		}
		seen[p.ID] = true
		switch p.Scope {
		case "", "none", "unit", "pct", "all":
		default:
			e.d.addRef("DAT01", pos, "people", fmt.Sprintf("%s: scope '%s' không hợp lệ (none | unit | pct | all)", p.ID, p.Scope), "", person(p.ID, p.Name, "scope"))
		}
	}
	codes := map[string]bool{}
	for _, t := range e.data.Tasks {
		if codes[t.Code] {
			e.d.addRef("DAT01", pos, "tasks", fmt.Sprintf("mã việc '%s' xuất hiện hai lần", t.Code), "", task(t, "code"))
		}
		codes[t.Code] = true
		switch t.Status {
		case "new", "doing", "done", "paused", "cancelled":
		default:
			e.d.addRef("DAT01", pos, "tasks", fmt.Sprintf("%s: status '%s' không hợp lệ (new | doing | done | paused | cancelled)", t.Code, t.Status), "", task(t, "status"))
		}
		if t.Status == "done" && t.Done == nil {
			e.d.addRef("DAT06", pos, "tasks", fmt.Sprintf("%s: đã xong, chưa ghi ngày xong", t.Code), "", task(t, "done"))
		}
		if t.Due == nil {
			e.d.addRef("DAT01", pos, "tasks", fmt.Sprintf("%s: thiếu hạn (due)", t.Code), "", task(t, "due"))
		}
	}
}

func (e *evaluator) report(err *undef, subj string) {
	if err == nil {
		return
	}
	key := subj + "|" + err.msg
	if e.evidOK[key] {
		return
	}
	e.evidOK[key] = true
	e.d.addRef(err.code, err.pos, subj, err.msg, "", err.ref)
}

func (e *evaluator) evaluate(ev *Eval, s *subject) *EvalResult {
	res := &EvalResult{Subject: s.id, Template: ev.Name}
	if s.person != nil {
		res.Name = s.person.Name
	} else {
		res.Name = ev.Title
		if res.Name == "" {
			res.Name = ev.Name
		}
	}
	subj := s.id
	var parts []weighted
	for _, p := range ev.Parts {
		pr := PartResult{Name: p.Name, Title: p.Title, Weight: p.Weight}
		switch {
		case p.Review != nil:
			pr.Mode = "review"
			v, err := e.reviewScore(p.Review, s, p.Name, p.Title, p.Pos)
			e.report(err, subj)
			if err == nil {
				pr.Score = fp(v)
			} else {
				pr.Note, pr.NoteRef = err.msg, err.ref
			}
		default:
			pr.Mode = "kpis"
			scores := map[string]*float64{}
			var items []weighted
			for _, it := range p.Items {
				ir := e.scoreItem(it, s, subj)
				pr.Items = append(pr.Items, ir)
				scores[it.KPI.Name] = ir.Score
				items = append(items, weighted{it.Weight, ir.Score})
			}
			if p.Score != nil {
				pr.Mode = "score"
				v, err := e.eval(p.Score, &ectx{sub: s, part: scores, pkg: e.pkg})
				e.report(err, subj)
				switch {
				case err != nil:
					pr.Note, pr.NoteRef = err.msg, err.ref
				case v.M:
					pr.Note = "các KPI trong công thức chưa có điểm"
				default:
					pr.Score = fp(v.N)
				}
			} else {
				sc, _ := e.aggregate(items)
				pr.Score = sc
			}
		}
		res.Parts = append(res.Parts, pr)
		parts = append(parts, weighted{p.Weight, pr.Score})
	}
	for _, k := range ev.Watch {
		wr := WatchResult{KPI: k.Name, Title: k.Title, Unit: k.Unit.String()}
		if k.owner != e.pkg {
			wr.KPI = k.Pkg + "." + k.Name
		}
		if v, err := e.kpiValue(k, s); err != nil {
			err = err.forKPI(wr.KPI, k.Title)
			wr.Note, wr.NoteRef = err.msg, err.ref
		} else {
			wr.Value = fp(v / unitScale(k.Unit))
		}
		res.Watch = append(res.Watch, wr)
	}
	res.Score, res.Coverage = e.aggregate(parts)
	// làm tròn 12 chữ số: tổng trọng số 0.3+0.2+… ra 0.9999999999999999 thay vì 1
	res.Coverage = math.Round(res.Coverage*1e12) / 1e12
	if res.Score != nil && ev.Grading != nil {
		res.Grade = ev.Grading.GradeOf(*res.Score)
	}
	return res
}

type weighted struct {
	w float64
	s *float64
}

// aggregate gộp điểm có trọng số; phần thiếu điểm bị loại và chia lại (coverage cho biết phần được tính).
func (e *evaluator) aggregate(xs []weighted) (*float64, float64) {
	sumWS, sumW := 0.0, 0.0
	for _, x := range xs {
		if x.s != nil {
			sumWS += x.w * *x.s
			sumW += x.w
		}
	}
	if sumW == 0 {
		return nil, 0
	}
	if m := e.pkg.Policy.WeightsMismatch; m == "bonus" || m == "as_is" {
		return fp(sumWS), sumW
	}
	return fp(sumWS / sumW), sumW
}

func (e *evaluator) scoreItem(it *PartItem, s *subject, subj string) ItemResult {
	k := it.KPI
	ir := ItemResult{KPI: k.Name, Title: k.Title, Mode: k.Mode, Weight: it.Weight, Unit: k.Unit.String()}
	if k.owner != e.pkg {
		ir.KPI = k.Pkg + "." + k.Name
	}
	if !k.Scorable {
		ir.Note = "KPI lỗi định nghĩa"
		return ir
	}
	if k.Mode == "review" {
		v, err := e.reviewScore(k.Review, s, k.Name, k.Title, it.Pos)
		err = err.forKPI(ir.KPI, k.Title)
		e.report(err, subj)
		if err != nil {
			ir.Note, ir.NoteRef = err.msg, err.ref
			return ir
		}
		ir.Score = fp(v)
		return ir
	}
	v, err := e.kpiValue(k, s)
	ir.Terms = e.terms(k, s)
	if err != nil {
		err = err.forKPI(ir.KPI, k.Title)
		e.report(err, subj)
		ir.Note, ir.NoteRef = err.msg, err.ref
		return ir
	}
	ir.Value = fp(v / unitScale(k.Unit))
	switch k.Mode {
	case "levels":
		lvl, sc := ScoreValue(k, v)
		ir.Level, ir.Score = lvl, fp(sc)
		ir.Threshold = threshold(k, v)
	case "score":
		c := &ectx{sub: s, kpi: k, value: v, target: k.Target, pkg: k.owner}
		if k.TargetInput {
			t, terr := e.target(k, s, it.Pos)
			if terr != nil {
				terr = terr.forKPI(ir.KPI, k.Title)
				e.report(terr, subj)
				ir.Note, ir.NoteRef = terr.msg, terr.ref
				return ir
			}
			c.target = &t
		}
		sv, err := e.eval(k.ScoreExpr, c)
		if err != nil {
			err = err.forKPI(ir.KPI, k.Title)
			e.report(err, subj)
			ir.Note, ir.NoteRef = err.msg, err.ref
			return ir
		}
		ir.Score = fp(sv.N)
		if k.Scale != nil {
			ir.Level = levelOfScore(k.Scale, sv.N)
		}
	}
	return ir
}

// threshold: ngưỡng gần nhất ≤ v và ngưỡng gần nhất > v (theo giá trị số), kèm tên mức mà mỗi ngưỡng mở ra.
func threshold(k *KPI, v float64) *Threshold {
	if k.Scale == nil || len(k.Thresholds) == 0 {
		return nil
	}
	t := &Threshold{}
	sc := unitScale(k.Unit)
	for i, b := range k.Thresholds {
		mark := &ThresholdMark{Value: b / sc, LevelName: k.Scale.Levels[i+1].Name}
		if b <= v+1e-12 {
			if t.Below == nil || b > t.Below.Value*sc {
				t.Below = mark
			}
		} else if t.Above == nil || b < t.Above.Value*sc {
			t.Above = mark
		}
	}
	return t
}

// terms: các số thành phần của công thức KPI — mỗi phép tính trên tập việc (count, sum, mean, min,
// max), mỗi measure, plan()/prev() và KPI được tham chiếu — theo thứ tự xuất hiện, không lặp.
// Số không tính được thì không có value.
func (e *evaluator) terms(k *KPI, s *subject) []Term {
	if k.Formula == nil {
		return nil
	}
	var out []Term
	seen := map[string]bool{}
	c := &ectx{sub: s, pkg: k.owner}
	add := func(x syntax.Expr, unit Unit, scale float64) {
		label := Words(k.owner, x)
		if seen[label] {
			return
		}
		seen[label] = true
		t := Term{Label: label, Unit: unit.String()}
		if unit.Dim.Dimensionless() && unit.Scale == 1 {
			t.Unit = "" // số trơn (vd tổng hệ số)
		}
		if v, err := e.eval(x, c); err == nil && !v.M {
			t.Value = fp(v.N / scale)
		}
		out = append(out, t)
	}
	var walk func(x syntax.Expr)
	walk = func(x syntax.Expr) {
		switch n := x.(type) {
		case *syntax.ParenExpr:
			walk(n.X)
		case *syntax.UnaryExpr:
			walk(n.X)
		case *syntax.BinaryExpr:
			walk(n.X)
			walk(n.Y)
		case *syntax.Ident, *syntax.SelectorExpr:
			switch d := e.lookup(n, c).(type) {
			case *Measure:
				add(n, d.Unit, unitScale(d.Unit))
			case *KPI:
				add(n, d.Unit, unitScale(d.Unit))
			}
		case *syntax.CallExpr:
			if sel, ok := n.Fun.(*syntax.SelectorExpr); ok && e.lookup(sel, c) == nil {
				if dim, ok := k.owner.termDims[n.Lparen]; ok {
					u := termUnit(dim)
					add(n, u, unitScale(u))
				}
				return
			}
			if id, ok := n.Fun.(*syntax.Ident); ok && (id.Name == "plan" || id.Name == "prev") {
				if m, ok := e.lookup(n.Args[0], c).(*Measure); ok {
					add(n, m.Unit, unitScale(m.Unit))
				}
				return
			}
			for _, a := range n.Args {
				walk(a)
			}
		}
	}
	walk(k.Formula)
	return out
}

// termUnit: đơn vị hiển thị của một phép tính trên tập việc: task, ngày (thời gian), hoặc đơn vị gốc.
func termUnit(d Dim) Unit {
	if d.Equal(Dim{"time": 1}) {
		return builtinUnits["day"]
	}
	if d.Dimensionless() {
		return builtinUnits["1"]
	}
	return Unit{d, 1, d.String()}
}

func unitScale(u Unit) float64 {
	if u.Scale == 0 {
		return 1
	}
	return u.Scale
}

func (e *evaluator) target(k *KPI, s *subject, pos syntax.Pos) (float64, *undef) {
	q, ok := e.data.Targets[s.id][k.Name]
	if !ok {
		return 0, newUndef("DAT02", fmt.Sprintf("KPI '%s' có target = input nhưng chưa có mục tiêu cho '%s' (targets.%s.%s)", k.Name, s.id, s.id, k.Name), pos).with(&Ref{Kind: "target", Name: k.Name, Title: k.Title})
	}
	v, msg := e.pkg.Units.quantity(q.Raw, k.Unit)
	if msg != "" {
		return 0, newUndef("DAT01", fmt.Sprintf("target của '%s': %s", k.Name, msg), e.data.pos(q.Line)).with(&Ref{Kind: "target", Name: k.Name, Title: k.Title})
	}
	return v, nil
}

// quota kiểm tra các dòng limit của grading trên những người được xếp loại cùng grading.
func (e *evaluator) quota(r *Report) {
	byGrading := map[*Grading][]*EvalResult{}
	tpl := map[string]*Eval{}
	for _, t := range e.pkg.Templates {
		tpl[t.Name] = t
	}
	for _, p := range r.People {
		if t := tpl[p.Template]; t != nil && t.Grading != nil && p.Grade != "" {
			byGrading[t.Grading] = append(byGrading[t.Grading], p)
		}
	}
	for g, people := range byGrading {
		count := map[string]int{}
		for _, p := range people {
			count[p.Grade]++
		}
		for _, l := range g.Limits {
			allowed := int(math.Floor(l.Ratio*float64(count[l.Of]) + 1e-9))
			if count[l.Grade] > allowed {
				var names []string
				for _, p := range people {
					if p.Grade == l.Grade {
						names = append(names, p.Name)
					}
				}
				sort.Strings(names)
				e.d.add("QTA01", l.Pos, "grading "+g.Name, fmt.Sprintf("%d người '%s' (%s) nhưng chỉ được tối đa %s × %d '%s' = %d", count[l.Grade], l.Grade,
					strings.Join(names, ", "), pct(l.Ratio), count[l.Of], l.Of, allowed), "Cấp có thẩm quyền chọn người giữ mức này; bộ chấm điểm không tự hạ loại.")
			}
		}
	}
}

// ───────────────────────── in báo cáo ─────────────────────────

func pctPtr(v *float64) string {
	if v == nil {
		return "—"
	}
	return fmtNum(*v*100, 1) + "%"
}

func cut(s string, n int) string {
	r := []rune(s)
	if len(r) <= n {
		return s
	}
	return string(r[:n-1]) + "…"
}

func pad(s string, n int) string {
	r := []rune(s)
	if len(r) >= n {
		return s
	}
	return s + strings.Repeat(" ", n-len(r))
}

func lpad(s string, n int) string {
	r := []rune(s)
	if len(r) >= n {
		return s
	}
	return strings.Repeat(" ", n-len(r)) + s
}

// Text dựng báo cáo dạng chữ. detail: in chi tiết người có id này ("all" = tất cả).
func (r *Report) Text(detail string) string {
	var b strings.Builder
	line := strings.Repeat("═", 104)
	fmt.Fprintf(&b, "%s\n KẾT QUẢ KPI — gói %s — kỳ %s\n%s\n", line, r.Package, r.Period, line)
	if len(r.Params) > 0 {
		var ps []string
		for _, p := range r.Params {
			s := p.Name + " = " + p.Value
			if p.Overridden {
				s += " (truyền vào)"
			}
			ps = append(ps, s)
		}
		fmt.Fprintf(&b, "Tham số: %s\n", strings.Join(ps, " · "))
	}
	if r.Org != nil {
		fmt.Fprintf(&b, "\n1. TỔ CHỨC — %s: %s → %s%s\n", r.Org.Name, pctPtr(r.Org.Score), r.Org.Grade, coverage(r.Org))
		writeParts(&b, r.Org)
	}
	if len(r.People) > 0 {
		fmt.Fprintf(&b, "\n2. CÁ NHÂN (%d người)\n", len(r.People))
		fmt.Fprintf(&b, "   %s%s%s%s%s   %s\n", pad("Người", 26), pad("Chức danh", 10), pad("Đơn vị", 8), pad("Template", 16), lpad("Điểm", 8), "Xếp loại")
		ps := append([]*EvalResult(nil), r.People...)
		sort.SliceStable(ps, func(i, j int) bool { return val(ps[i].Score) > val(ps[j].Score) })
		for _, p := range ps {
			g := p.Grade
			if p.CappedFrom != "" {
				g += " (hạ từ " + p.CappedFrom + ")"
			}
			fmt.Fprintf(&b, "   %s%s%s%s%s   %s%s\n", pad(cut(p.Name, 25), 26), pad(p.Title, 10), pad(p.Unit, 8), pad(cut(p.Template, 15), 16), lpad(pctPtr(p.Score), 8), g, coverage(p))
		}
		for _, p := range r.People {
			if detail == "all" || detail == p.Subject {
				fmt.Fprintf(&b, "\n── %s (%s, %s) — template %s: %s → %s%s\n", p.Name, p.Title, p.Subject, p.Template, pctPtr(p.Score), p.Grade, coverage(p))
				writeParts(&b, p)
			}
		}
	}
	return b.String()
}

func val(v *float64) float64 {
	if v == nil {
		return -1
	}
	return *v
}

func coverage(r *EvalResult) string {
	if r.Score != nil && r.Coverage < 0.9999 {
		return fmt.Sprintf("  (chỉ tính trên %s trọng số)", fmtNum(r.Coverage*100, 1)+"%")
	}
	return ""
}

func writeParts(b *strings.Builder, r *EvalResult) {
	for _, p := range r.Parts {
		note := ""
		if p.Note != "" {
			note = "  (" + p.Note + ")"
		}
		fmt.Fprintf(b, "   ▸ %s %s — trọng số %s — %s%s\n", p.Name, quoteIf(p.Title), fmtNum(p.Weight*100, 1)+"%", pctPtr(p.Score), note)
		for _, it := range p.Items {
			v := "—"
			if it.Value != nil {
				v = fmtNum(*it.Value, 2) + " " + it.Unit
			}
			lvl := ""
			if it.Level > 0 {
				lvl = fmt.Sprintf("mức %d", it.Level)
			}
			extra := ""
			if it.Score == nil && it.Note != "" {
				extra = "   (" + cut(it.Note, 70) + ")"
			}
			fmt.Fprintf(b, "       %s%s%s%s%s%s%s\n", pad(cut(it.KPI, 22), 23), pad(cut(it.Title, 34), 35), lpad(cut(v, 18), 19), lpad(lvl, 7), lpad(pctPtr(it.Score), 9), lpad(fmtNum(it.Weight*100, 1)+"%", 8), extra)
		}
	}
}

func quoteIf(s string) string {
	if s == "" {
		return ""
	}
	return "\"" + s + "\""
}
