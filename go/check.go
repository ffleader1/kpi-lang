package kpil

import (
	"fmt"
	"math"
	"strings"

	"kpil/syntax"
)

type checker struct {
	pkg   *Package
	d     *Diags
	opt   Options
	decls []*syntax.BlockDecl // theo thứ tự xuất hiện
	units []*syntax.UnitDecl
	parms []*syntax.ParamDecl
}

const eps = 1e-9

func (c *checker) err(code string, pos syntax.Pos, subj, msg string) {
	c.d.add(code, pos, subj, msg, "")
}
func (c *checker) errh(code string, pos syntax.Pos, subj, msg, hint string) {
	c.d.add(code, pos, subj, msg, hint)
}

// ───────────────────────── thu thập khai báo ─────────────────────────

func (c *checker) collect(files []*syntax.File) {
	for _, f := range files {
		if f == nil {
			continue
		}
		for _, dcl := range f.Decls {
			switch x := dcl.(type) {
			case *syntax.UnitDecl:
				c.units = append(c.units, x)
			case *syntax.ParamDecl:
				c.parms = append(c.parms, x)
			case *syntax.BlockDecl:
				c.decls = append(c.decls, x)
			}
		}
	}
}

func (c *checker) declare(name *syntax.Ident, v any, what string) bool {
	if name == nil {
		return false
	}
	if _, ok := c.pkg.Imports[name.Name]; ok {
		c.err("REF02", name.Pos, "", fmt.Sprintf("tên '%s' trùng với tên gói đã import", name.Name))
		return false
	}
	if old, ok := c.pkg.names[name.Name]; ok {
		c.err("REF02", name.Pos, "", fmt.Sprintf("%s '%s' trùng tên với %s đã khai báo ở %s", what, name.Name, kindOf(old), shortPos(posOf(old))))
		return false
	}
	if reservedNames[name.Name] {
		c.err("REF02", name.Pos, "", fmt.Sprintf("'%s' là tên dành riêng của ngôn ngữ, chọn tên khác", name.Name))
		return false
	}
	c.pkg.names[name.Name] = v
	return true
}

// Tên có sẵn không được đặt lại.
var reservedNames = map[string]bool{"tasks": true, "input": true, "value": true, "target": true, "plan": true, "prev": true,
	"abs": true, "min": true, "max": true, "mean": true, "clamp": true, "tag": true, "coalesce": true, "org": true,
	"feed": true, "attr": true, "if": true}

func kindOf(v any) string {
	switch v.(type) {
	case *Param:
		return "param"
	case *Measure:
		return "measure"
	case *KPI:
		return "kpi"
	case *Scale:
		return "scale"
	case *Grading:
		return "grading"
	case *Eval:
		return "org/template"
	case *Doc:
		return "doc"
	case *SubjectType:
		return "subject"
	}
	return "khai báo"
}

func posOf(v any) syntax.Pos {
	switch x := v.(type) {
	case *Param:
		return x.Pos
	case *Measure:
		return x.Pos
	case *KPI:
		return x.Pos
	case *Scale:
		return x.Pos
	case *Grading:
		return x.Pos
	case *Eval:
		return x.Pos
	case *Doc:
		return x.Pos
	case *SubjectType:
		return x.Pos
	}
	return syntax.Pos{}
}

// settings đọc các thuộc tính của một khối, báo trùng (SYN05) và thuộc tính lạ (SYN04).
func (c *checker) settings(b *syntax.Block, owner string, allowed ...string) (map[string]*syntax.Setting, []syntax.Item) {
	out := map[string]*syntax.Setting{}
	var rest []syntax.Item
	if b == nil {
		return out, nil
	}
	ok := map[string]bool{}
	for _, a := range allowed {
		ok[a] = true
	}
	for _, it := range b.Items {
		s, isSet := it.(*syntax.Setting)
		if !isSet {
			rest = append(rest, it)
			continue
		}
		if !ok[s.Name.Name] {
			c.errh("SYN04", s.Name.Pos, owner, fmt.Sprintf("thuộc tính '%s' không dùng được trong %s", s.Name.Name, owner),
				"Các thuộc tính hợp lệ: "+strings.Join(allowed, ", "))
			continue
		}
		if prev, dup := out[s.Name.Name]; dup {
			c.err("SYN05", s.Name.Pos, owner, fmt.Sprintf("'%s' đã khai báo ở dòng %d", s.Name.Name, prev.Name.Pos.Line))
			continue
		}
		out[s.Name.Name] = s
	}
	return out, rest
}

func (c *checker) noItems(rest []syntax.Item, owner string) {
	for _, it := range rest {
		c.err("SYN04", it.Start(), owner, fmt.Sprintf("dòng này không đặt được trong %s", owner))
	}
}

func ident(e syntax.Expr) (string, bool) {
	if id, ok := e.(*syntax.Ident); ok {
		return id.Name, true
	}
	return "", false
}

func strLit(e syntax.Expr) (string, bool) {
	if s, ok := e.(*syntax.StringLit); ok {
		return s.Value, true
	}
	return "", false
}

func title(s *syntax.StringLit) string {
	if s == nil {
		return ""
	}
	return s.Value
}

// ───────────────────────── chạy kiểm tra ─────────────────────────

func (c *checker) run() {
	pkg := c.pkg
	// 1. đơn vị
	for _, u := range c.units {
		for _, it := range u.Items {
			if _, exists := builtinUnits[it.Name.Name]; exists {
				c.err("REF02", it.Name.Pos, "", fmt.Sprintf("'%s' là đơn vị có sẵn, không khai báo lại", it.Name.Name))
				continue
			}
			if _, dup := pkg.Units.custom[it.Name.Name]; dup {
				c.err("REF02", it.Name.Pos, "", fmt.Sprintf("đơn vị '%s' khai báo hai lần", it.Name.Name))
				continue
			}
			if it.Title != nil {
				if pkg.unitTitles == nil {
					pkg.unitTitles = map[string]string{}
				}
				pkg.unitTitles[it.Name.Name] = it.Title.Value
			}
			if it.Value == nil {
				pkg.Units.Declare(it.Name.Name)
				continue
			}
			n, ok := it.Value.(*syntax.NumberLit)
			if !ok || n.Unit == nil || n.Percent {
				c.err("SYN03", it.Value.Start(), "", fmt.Sprintf("bí danh đơn vị phải có dạng 'unit %s = <số> <đơn vị>', vd unit trieuDong = 1000000 VND", it.Name.Name))
				continue
			}
			base, err := pkg.Units.FromExpr(n.Unit)
			if err != nil {
				c.err("SYN03", n.Unit.Pos, "", err.Error())
				continue
			}
			pkg.Units.Alias(it.Name.Name, Unit{base.Dim, base.Scale * n.Value, it.Name.Name})
		}
	}
	// 2. khai báo tên
	for _, pd := range c.parms {
		if pd.Name == nil {
			continue
		}
		p := &Param{Name: pd.Name.Name, Title: title(pd.Title), Pos: pd.Name.Pos, Pkg: pkg.Name, owner: pkg}
		if c.declare(pd.Name, p, "param") {
			pkg.Params = append(pkg.Params, p)
		}
	}
	var evals []*syntax.BlockDecl
	var policyDecl *syntax.BlockDecl
	for _, b := range c.decls {
		switch b.Kind {
		case syntax.MEASURE:
			m := &Measure{Name: nameOf(b), Title: title(b.Title), Pos: b.Pos, Pkg: pkg.Name, decl: b, owner: pkg}
			if c.declare(b.Name, m, "measure") {
				pkg.Measures = append(pkg.Measures, m)
			}
		case syntax.KPI:
			k := &KPI{Name: nameOf(b), Title: title(b.Title), Pos: b.Pos, Pkg: pkg.Name, decl: b, owner: pkg}
			if b.Weight != nil {
				c.err("SYN04", b.Weight.Start(), "kpi "+k.Name, "'weight' chỉ dùng cho kpi đặt trong part")
			}
			if c.declare(b.Name, k, "kpi") {
				pkg.KPIs = append(pkg.KPIs, k)
			}
		case syntax.SCALE:
			s := &Scale{Name: nameOf(b), Pos: b.Pos}
			if c.declare(b.Name, s, "scale") {
				pkg.Scales = append(pkg.Scales, s)
			}
		case syntax.GRADING:
			g := &Grading{Name: nameOf(b), Pos: b.Pos, Pkg: pkg.Name}
			if c.declare(b.Name, g, "grading") {
				pkg.Gradings = append(pkg.Gradings, g)
			}
		case syntax.ORG, syntax.TEMPLATE:
			evals = append(evals, b)
		case syntax.DOC:
			dc := &Doc{Name: nameOf(b), Title: title(b.Title), Pos: b.Pos}
			if c.declare(b.Name, dc, "doc") {
				pkg.Docs = append(pkg.Docs, dc)
				c.doc(dc, b)
			}
		case syntax.SUBJECT:
			st := &SubjectType{Name: nameOf(b), Title: title(b.Title), Pos: b.Pos}
			if c.declare(b.Name, st, "subject") {
				pkg.Subjects = append(pkg.Subjects, st)
			}
		case syntax.POLICY:
			if policyDecl != nil {
				c.err("REF02", b.Pos, "", "chỉ được có một khối policy")
				continue
			}
			policyDecl = b
		}
	}
	// 3. policy trước (ảnh hưởng mức độ các luật sau)
	if policyDecl != nil {
		c.policy(policyDecl)
	}
	// 4. tham số (có thể bị ghi đè từ ngoài)
	c.params()
	// 5. thang điểm, xếp loại
	for _, b := range c.decls {
		switch b.Kind {
		case syntax.SCALE:
			if s, ok := pkg.names[nameOf(b)].(*Scale); ok && s.Pos == b.Pos {
				c.scale(s, b)
			}
		case syntax.GRADING:
			if g, ok := pkg.names[nameOf(b)].(*Grading); ok && g.Pos == b.Pos {
				c.grading(g, b)
			}
		}
	}
	// 6. measure, kpi
	for _, m := range pkg.Measures {
		c.measureHeader(m)
	}
	for _, m := range pkg.Measures {
		c.measureFrom(m, map[string]bool{})
	}
	for _, k := range pkg.KPIs {
		c.kpiHeader(k)
	}
	for _, k := range pkg.KPIs {
		c.inferKPI(k, nil)
	}
	for _, k := range pkg.KPIs {
		c.kpiScoring(k)
	}
	// 7. loại đối tượng, org, template
	for _, b := range c.decls {
		if st, ok := pkg.names[nameOf(b)].(*SubjectType); ok && b.Kind == syntax.SUBJECT && st.Pos == b.Pos {
			c.subject(st, b)
		}
	}
	for _, b := range evals {
		c.eval(b)
	}
	c.templateOverlap()
	c.docLiterals()
	// 8. không dùng tới
	if !pkg.Std {
		c.unused()
	}
}

func nameOf(b *syntax.BlockDecl) string {
	if b.Name == nil {
		return "_"
	}
	return b.Name.Name
}

// ───────────────────────── policy ─────────────────────────

var policySev = map[string]bool{"weights_sum_100": true, "require_source": true, "require_frequency": true, "require_target": true,
	"frequency_consistency": true, "unused": true, "quota": true, "require_basis": true, "max_kpis_per_part": false, "qualitative_max": false}

func (c *checker) policy(b *syntax.BlockDecl) {
	p := c.pkg.Policy
	allowed := []string{"weights_sum_100", "weights_mismatch", "require_source", "require_frequency", "require_target",
		"frequency_consistency", "unused", "quota", "require_basis", "qualitative_max", "max_kpis_per_part"}
	set, rest := c.settings(b.Body, "policy", allowed...)
	c.noItems(rest, "policy")
	for _, k := range allowed {
		s, ok := set[k]
		if !ok {
			continue
		}
		switch k {
		case "weights_mismatch":
			v, _ := ident(s.Value)
			if v != "normalize" && v != "bonus" && v != "as_is" {
				c.err("POL01", s.Value.Start(), "policy", "weights_mismatch chỉ nhận: normalize | bonus | as_is")
				continue
			}
			p.WeightsMismatch = v
		case "qualitative_max":
			v, dim, ok := c.constEval(s.Value, &envConst{expect: &pctUnit, subj: "policy"})
			if !ok || !dim.Dimensionless() || v < 0 || v > 1 {
				c.err("POL01", s.Value.Start(), "policy", "qualitative_max phải là phần trăm từ 0% đến 100%")
				continue
			}
			p.QualitativeMax = v
		case "max_kpis_per_part":
			n, ok := s.Value.(*syntax.NumberLit)
			if !ok || n.Percent || n.Unit != nil || n.Value < 1 || n.Value != math.Trunc(n.Value) {
				c.err("POL01", s.Value.Start(), "policy", "max_kpis_per_part phải là số nguyên dương")
				continue
			}
			p.MaxKPIs = int(n.Value)
		default:
			v, _ := ident(s.Value)
			sev, ok := parseSeverity(v)
			if !ok {
				c.err("POL01", s.Value.Start(), "policy", fmt.Sprintf("%s chỉ nhận: error | warning | info | off", k))
				continue
			}
			p.sev[k] = sev
		}
	}
	if s, ok := p.sev["weights_sum_100"]; ok && s != Error && p.WeightsMismatch == "" {
		c.errh("POL01", b.Pos, "policy", "hạ weights_sum_100 xuống "+s.Key()+" nhưng chưa khai báo weights_mismatch",
			"Nới lỏng luật trọng số phải nói rõ phần lệch xử lý thế nào: weights_mismatch = normalize | bonus | as_is.")
		delete(p.sev, "weights_sum_100")
	}
	// max_kpis_per_part/qualitative_max dùng mức mặc định của luật
	_ = policySev
}

// ───────────────────────── văn bản căn cứ & mô tả ─────────────────────────

func (c *checker) doc(dc *Doc, b *syntax.BlockDecl) {
	subj := "doc " + dc.Name
	set, rest := c.settings(b.Body, subj, "number", "url", "note")
	c.noItems(rest, subj)
	for _, k := range []string{"number", "url", "note"} {
		s, ok := set[k]
		if !ok {
			continue
		}
		v, isStr := strLit(s.Value)
		if !isStr {
			c.err("TYP01", s.Value.Start(), subj, k+" phải là chuỗi")
			continue
		}
		switch k {
		case "number":
			dc.Number = v
		case "url":
			dc.URL = v
		case "note":
			dc.Note = v
		}
	}
}

// subject đọc thân của một khai báo subject (v5, §18.1).
func (c *checker) subject(st *SubjectType, b *syntax.BlockDecl) {
	subj := "subject " + st.Name
	set, rest := c.settings(b.Body, subj, "what", "note", "kind", "map")
	c.noItems(rest, subj)
	st.Meta = c.meta(set, subj)
	for _, k := range []string{"kind", "map"} {
		s, ok := set[k]
		if !ok {
			continue
		}
		v, isStr := strLit(s.Value)
		if !isStr || !reSubjectKey.MatchString(v) {
			c.errh("TYP02", s.Value.Start(), subj, k+" phải là chuỗi chữ thường, số, '_' hoặc '-'", `vd: kind = "co_so_gd", map = "vietnam"`)
			continue
		}
		if k == "kind" {
			st.Kind = v
		} else {
			st.Map = v
		}
	}
}

// metaKeys: các thuộc tính mô tả dùng chung cho kpi, measure, part, param.
var metaKeys = []string{"what", "basis", "note"}

// meta đọc what, note, basis từ các thuộc tính đã lấy ra.
func (c *checker) meta(set map[string]*syntax.Setting, subj string) Meta {
	var m Meta
	for _, k := range []string{"what", "note"} {
		s, ok := set[k]
		if !ok {
			continue
		}
		v, isStr := strLit(s.Value)
		if !isStr {
			c.errh("TYP01", s.Value.Start(), subj, k+" phải là chuỗi", `vd: what = "Tỷ lệ việc xong đúng hạn trong các việc đã đến hạn"`)
			continue
		}
		c.checkInterp(v, s.Value.Start(), subj, k)
		if k == "what" {
			m.What, m.whatSrc, m.whatPos = v, v, s.Value.Start()
		} else {
			m.Note, m.noteSrc, m.notePos = v, v, s.Value.Start()
		}
	}
	s, ok := set["basis"]
	if !ok {
		return m
	}
	l, isList := s.Value.(*syntax.ListLit)
	if !isList {
		c.errh("TYP01", s.Value.Start(), subj, "basis là danh sách văn bản căn cứ", `vd: basis = [KH2027("PL2 mục XII.15"), CT57]`)
		return m
	}
	for _, e := range l.Elems {
		var id *syntax.Ident
		at := ""
		switch x := e.(type) {
		case *syntax.Ident:
			id = x
		case *syntax.CallExpr:
			fid, ok1 := x.Fun.(*syntax.Ident)
			var sl string
			ok2 := len(x.Args) == 1
			if ok2 {
				sl, ok2 = strLit(x.Args[0])
			}
			if !ok1 || !ok2 {
				c.errh("TYP02", e.Start(), subj, "mỗi căn cứ là tên một doc, có thể kèm vị trí trong văn bản", `vd: KH2027("PL2 mục XII.15")`)
				continue
			}
			id, at = fid, sl
		default:
			c.errh("TYP01", e.Start(), subj, "mỗi căn cứ là tên một doc, có thể kèm vị trí trong văn bản", `vd: KH2027("PL2 mục XII.15")`)
			continue
		}
		d, isDoc := c.pkg.names[id.Name].(*Doc)
		if !isDoc {
			var docs []string
			for _, x := range c.pkg.Docs {
				docs = append(docs, x.Name)
			}
			msg := fmt.Sprintf("'%s' không phải một doc đã khai báo%s", id.Name, suggest(id.Name, docs))
			if _, other := c.pkg.names[id.Name]; other {
				msg = fmt.Sprintf("'%s' là %s, không phải doc", id.Name, kindOf(c.pkg.names[id.Name]))
			}
			c.errh("REF01", id.Pos, subj, msg, `Khai báo văn bản: doc KH2027 "Kế hoạch nhiệm vụ năm 2027 của Bộ" { number = "…" }`)
			continue
		}
		d.used = true
		m.Basis = append(m.Basis, BasisRef{Doc: d.Name, At: at})
	}
	return m
}

// ───────────────────────── tham số ─────────────────────────

func (c *checker) params() {
	byName := map[string]*syntax.ParamDecl{}
	for _, pd := range c.parms {
		if pd.Name != nil {
			byName[pd.Name.Name] = pd
		}
	}
	for _, name := range sortedKeys(c.opt.Params) {
		if alias, pname, ok := strings.Cut(name, "."); ok {
			c.overrideStd(alias, pname, c.opt.Params[name])
			continue
		}
		if _, ok := byName[name]; !ok {
			c.errh("PAR01", syntax.Pos{File: "(tham số)"}, "", fmt.Sprintf("không có tham số '%s' trong bộ KPI", name),
				"Các tham số có: "+strings.Join(paramNames(c.pkg), ", "))
		}
	}
	for _, p := range c.pkg.Params {
		pd := byName[p.Name]
		if pd.Body != nil {
			set, rest := c.settings(pd.Body, "param "+p.Name, metaKeys...)
			c.noItems(rest, "param "+p.Name)
			p.Meta = c.meta(set, "param "+p.Name)
		}
		if bl, isBool := pd.Default.(*syntax.BoolLit); isBool {
			c.boolParam(p, pd, bl)
			continue
		}
		v, dim, ok := c.constEval(pd.Default, nil)
		if !ok {
			continue
		}
		p.Value, p.Unit = v, unitForDim(dim, pd.Default)
		p.Raw = syntax.ExprString(pd.Default)
		p.defRaw = p.Raw
		if pd.Range != nil {
			lo, dl, ok1 := c.constEval(pd.Range.Lo, nil)
			hi, dh, ok2 := c.constEval(pd.Range.Hi, nil)
			if ok1 && ok2 {
				if !dl.Equal(dim) || !dh.Equal(dim) {
					c.err("UNI03", pd.Range.Lo.Start(), "param "+p.Name, fmt.Sprintf("khoảng hợp lệ khác đơn vị với giá trị mặc định (%s)", displayDim(Unit{Dim: dim})))
				} else if lo > hi {
					c.err("PAR02", pd.Range.Lo.Start(), "param "+p.Name, "khoảng hợp lệ có cận dưới lớn hơn cận trên")
				} else {
					p.Lo, p.Hi = &lo, &hi
					if v < lo-eps || v > hi+eps {
						c.err("PAR02", pd.Default.Start(), "param "+p.Name, fmt.Sprintf("giá trị mặc định %s nằm ngoài khoảng %s", p.Raw, syntax.ExprString(pd.Range)))
					}
				}
			}
		}
		if raw, ok := c.opt.Params[p.Name]; ok {
			x, errs := syntax.ParseExpr("(tham số "+p.Name+")", raw)
			if len(errs) > 0 {
				c.err("PAR02", syntax.Pos{File: "(tham số)"}, "param "+p.Name, fmt.Sprintf("giá trị %q không đọc được: %s", raw, errs[0].Msg))
				continue
			}
			ov, od, ok := c.constEval(x, &envConst{expect: &p.Unit})
			if !ok {
				continue
			}
			if !od.Equal(dim) {
				c.err("UNI03", syntax.Pos{File: "(tham số)"}, "param "+p.Name, fmt.Sprintf("giá trị %q có đơn vị %s, tham số cần %s", raw, displayDim(Unit{Dim: od}), displayDim(Unit{Dim: dim})))
				continue
			}
			if p.Lo != nil && (ov < *p.Lo-eps || ov > *p.Hi+eps) {
				c.err("PAR02", syntax.Pos{File: "(tham số)"}, "param "+p.Name, fmt.Sprintf("giá trị %q nằm ngoài khoảng cho phép %s", raw, syntax.ExprString(pd.Range)))
				continue
			}
			p.Value, p.Overridden, p.Raw = ov, true, raw
		}
	}
}

// boolParam: tham số có/không, vd param canNgayXong "…" = false. Truyền từ ngoài: "true" | "false".
func (c *checker) boolParam(p *Param, pd *syntax.ParamDecl, bl *syntax.BoolLit) {
	p.Bool, p.BoolValue, p.Raw = true, bl.Value, syntax.ExprString(bl)
	if pd.Range != nil {
		c.err("PAR02", pd.Range.Lo.Start(), "param "+p.Name, "tham số có/không (true | false) không có khoảng hợp lệ")
	}
	if raw, ok := c.opt.Params[p.Name]; ok {
		if v, good := parseBoolParam(raw); good {
			p.BoolValue, p.Overridden, p.Raw = v, true, raw
		} else {
			c.err("PAR02", syntax.Pos{File: "(tham số)"}, "param "+p.Name, fmt.Sprintf("giá trị %q không hợp lệ: tham số có/không chỉ nhận true hoặc false", raw))
		}
	}
}

func parseBoolParam(raw string) (bool, bool) {
	switch strings.TrimSpace(raw) {
	case "true":
		return true, true
	case "false":
		return false, true
	}
	return false, false
}

// overrideStd: tham số của gói chuẩn truyền từ ngoài, vd nd335.mucTruMoiLoi=20%.
func (c *checker) overrideStd(alias, name, raw string) {
	pos := syntax.Pos{File: "(tham số)"}
	ip, ok := c.pkg.Imports[alias]
	if !ok {
		c.err("PAR01", pos, "", fmt.Sprintf("tham số '%s.%s': chưa import gói '%s'", alias, name, alias))
		return
	}
	var p *Param
	for _, x := range ip.Params {
		if x.Name == name {
			p = x
		}
	}
	if p == nil {
		c.errh("PAR01", pos, "", fmt.Sprintf("gói '%s' không có tham số '%s'", alias, name), "Các tham số có: "+strings.Join(paramNames(ip), ", "))
		return
	}
	if p.Bool {
		if v, good := parseBoolParam(raw); good {
			p.BoolValue, p.Overridden, p.Raw = v, true, raw
		} else {
			c.err("PAR02", pos, "param "+alias+"."+name, fmt.Sprintf("giá trị %q không hợp lệ: tham số có/không chỉ nhận true hoặc false", raw))
		}
		return
	}
	x, errs := syntax.ParseExpr("(tham số "+alias+"."+name+")", raw)
	if len(errs) > 0 {
		c.err("PAR02", pos, "param "+alias+"."+name, fmt.Sprintf("giá trị %q không đọc được: %s", raw, errs[0].Msg))
		return
	}
	v, dim, ok := c.constEval(x, &envConst{expect: &p.Unit})
	if !ok {
		return
	}
	if !dim.Equal(p.Unit.Dim) {
		c.err("UNI03", pos, "param "+alias+"."+name, fmt.Sprintf("giá trị %q có đơn vị %s, tham số cần %s", raw, displayDim(Unit{Dim: dim}), displayDim(p.Unit)))
		return
	}
	if p.Lo != nil && (v < *p.Lo-eps || v > *p.Hi+eps) {
		c.err("PAR02", pos, "param "+alias+"."+name, fmt.Sprintf("giá trị %q nằm ngoài khoảng cho phép", raw))
		return
	}
	p.Value, p.Overridden, p.Raw = v, true, raw
}

func paramNames(p *Package) []string {
	var out []string
	for _, x := range p.Params {
		out = append(out, x.Name)
	}
	return out
}

func unitForDim(d Dim, src syntax.Expr) Unit {
	if n, ok := src.(*syntax.NumberLit); ok && n.Percent {
		return builtinUnits["pct"]
	}
	if d.Dimensionless() {
		return builtinUnits["1"]
	}
	return Unit{d, 1, d.String()}
}

// ───────────────────────── scale & grading ─────────────────────────

func (c *checker) scale(s *Scale, b *syntax.BlockDecl) {
	subj := "scale " + s.Name
	set, rest := c.settings(b.Body, subj, "step")
	s.Step = 0.05
	if st, ok := set["step"]; ok {
		v, dim, ok := c.constEval(st.Value, &envConst{expect: &pctUnit, subj: subj})
		if ok && (!dim.Dimensionless() || v <= 0) {
			c.err("SCL01", st.Value.Start(), subj, "step phải là phần trăm dương, vd 5%")
		} else if ok {
			s.Step = v
		}
	}
	s.Target = -1
	for _, it := range rest {
		l, ok := it.(*syntax.LevelStmt)
		if !ok {
			c.errh("SYN04", it.Start(), subj, "trong scale chỉ có các dòng level và step", `vd: level "Hoàn thành tốt" 100%..110% target`)
			continue
		}
		lo, d1, ok1 := c.constEval(l.Range.Lo, &envConst{expect: &pctUnit, subj: subj})
		hi, d2, ok2 := c.constEval(l.Range.Hi, &envConst{expect: &pctUnit, subj: subj})
		if !ok1 || !ok2 {
			continue
		}
		if !d1.Dimensionless() || !d2.Dimensionless() {
			c.err("SCL01", l.Pos, subj, "khoảng điểm của level phải ghi bằng %")
			continue
		}
		s.Levels = append(s.Levels, &Level{Name: l.Title.Value, Lo: lo, Hi: hi, Target: l.Target, Pos: l.Pos})
	}
	if len(s.Levels) < 2 {
		c.err("SCL01", s.Pos, subj, "cần ít nhất 2 level")
		return
	}
	for i, lv := range s.Levels {
		if lv.Lo > lv.Hi+eps {
			c.err("SCL01", lv.Pos, subj, fmt.Sprintf("level '%s': cận dưới %s lớn hơn cận trên %s", lv.Name, pct(lv.Lo), pct(lv.Hi)))
		}
		for _, x := range []float64{lv.Lo, lv.Hi} {
			if r := x / s.Step; math.Abs(r-math.Round(r)) > 1e-6 {
				c.err("SCL01", lv.Pos, subj, fmt.Sprintf("level '%s': %s không phải bội số của step %s", lv.Name, pct(x), pct(s.Step)))
			}
		}
		if i > 0 {
			pv := s.Levels[i-1]
			if lv.Lo <= pv.Hi+eps {
				c.err("SCL01", lv.Pos, subj, fmt.Sprintf("level '%s' (từ %s) chồng lên level trước (đến %s)", lv.Name, pct(lv.Lo), pct(pv.Hi)))
			} else if lv.Lo-pv.Hi > s.Step+eps {
				c.err("SCL01", lv.Pos, subj, fmt.Sprintf("hở quá một step giữa '%s' và '%s'", pv.Name, lv.Name))
			}
		}
		if lv.Target {
			if s.Target >= 0 {
				c.err("SCL01", lv.Pos, subj, "chỉ một level được đánh dấu target")
			}
			s.Target = i
		}
	}
	if s.Target < 0 {
		for i, lv := range s.Levels {
			if math.Abs(lv.Lo-1) < eps {
				s.Target = i
			}
		}
	}
	if s.Target < 0 {
		c.errh("SCL01", s.Pos, subj, "không xác định được level 'đạt mục tiêu'", "Đánh dấu một level bằng từ 'target', hoặc cho một level bắt đầu ở 100%.")
		s.Target = len(s.Levels) - 1
	}
}

func (c *checker) grading(g *Grading, b *syntax.BlockDecl) {
	subj := "grading " + g.Name
	_, rest := c.settings(b.Body, subj)
	var limits []*syntax.LimitStmt
	for _, it := range rest {
		switch x := it.(type) {
		case *syntax.GradeStmt:
			v, dim, ok := c.constEval(x.Value, &envConst{expect: &pctUnit, subj: subj})
			if !ok {
				continue
			}
			if !dim.Dimensionless() {
				c.err("SCL02", x.Value.Start(), subj, "ngưỡng xếp loại ghi bằng % (thang 100 điểm: 90 điểm = 90%)")
				continue
			}
			gr := &Grade{Name: x.Title.Value, From: math.Inf(-1), Below: math.Inf(1), Pos: x.Title.Pos}
			switch x.Op {
			case syntax.GEQ:
				gr.From = v
			case syntax.LSS:
				gr.Below = v
			default:
				c.errh("SCL02", x.OpPos, subj, "dòng xếp loại chỉ dùng '>=' (từ … trở lên) hoặc '<' (dưới …)", "Mỗi loại là khoảng [cận dưới, cận dưới của loại cao hơn).")
				continue
			}
			for _, o := range g.Grades {
				if o.Name == gr.Name {
					c.err("SCL02", gr.Pos, subj, fmt.Sprintf("loại '%s' khai báo hai lần", gr.Name))
				}
			}
			g.Grades = append(g.Grades, gr)
		case *syntax.LimitStmt:
			limits = append(limits, x)
		default:
			c.errh("SYN04", it.Start(), subj, "trong grading chỉ có dòng \"Tên loại\" >= x% và dòng limit", "")
		}
	}
	if len(g.Grades) == 0 {
		hasRows := false
		for _, it := range rest {
			if _, ok := it.(*syntax.GradeStmt); ok {
				hasRows = true
			}
		}
		if !hasRows { // có dòng nhưng dòng nào cũng lỗi thì đã báo ở từng dòng
			c.err("SCL02", g.Pos, subj, "chưa có loại nào")
		}
		return
	}
	// sắp xếp: loại '<' đứng đầu (thấp nhất), các loại '>=' theo cận dưới tăng dần; cận trên = cận dưới của loại kế
	var below []*Grade
	var from []*Grade
	for _, x := range g.Grades {
		if math.IsInf(x.From, -1) {
			below = append(below, x)
		} else {
			from = append(from, x)
		}
	}
	if len(below) > 1 {
		c.err("SCL02", below[1].Pos, subj, "chỉ một loại được dùng '<' (loại thấp nhất)")
	}
	for i := 0; i < len(from); i++ {
		for j := i + 1; j < len(from); j++ {
			if from[j].From < from[i].From {
				from[i], from[j] = from[j], from[i]
			}
		}
	}
	for i := 1; i < len(from); i++ {
		if math.Abs(from[i].From-from[i-1].From) < eps {
			c.err("SCL02", from[i].Pos, subj, fmt.Sprintf("hai loại cùng cận dưới %s", pct(from[i].From)))
		}
	}
	for i := range from {
		if i+1 < len(from) {
			from[i].Below = from[i+1].From
		}
	}
	var sorted []*Grade
	if len(below) > 0 {
		lo := below[0]
		if len(from) == 0 {
			c.err("SCL02", lo.Pos, subj, fmt.Sprintf("không phủ điểm từ %s trở lên", pct(lo.Below)))
		} else if math.Abs(lo.Below-from[0].From) > eps {
			kind := "bị hở"
			if lo.Below > from[0].From {
				kind = "chồng lấn"
			}
			c.errh("SCL02", from[0].Pos, subj, fmt.Sprintf("'%s' (dưới %s) và '%s' (từ %s) %s", lo.Name, pct(lo.Below), from[0].Name, pct(from[0].From), kind),
				"Mỗi mức điểm phải thuộc đúng một loại.")
		}
		sorted = append(sorted, lo)
	} else if len(from) > 0 && from[0].From > eps {
		c.errh("SCL02", from[0].Pos, subj, fmt.Sprintf("không phủ điểm dưới %s", pct(from[0].From)), `Thêm một loại thấp nhất, vd "Không hoàn thành" < 50%`)
	}
	g.Grades = append(sorted, from...)
	for _, l := range limits {
		v, dim, ok := c.constEval(l.Ratio, &envConst{expect: &pctUnit, subj: subj})
		if !ok {
			continue
		}
		if !dim.Dimensionless() || v < 0 {
			c.err("SCL02", l.Ratio.Start(), subj, "tỷ lệ trong limit ghi bằng %")
			continue
		}
		if g.Rank(l.Grade.Value) < 0 {
			c.err("REF01", l.Grade.Pos, subj, fmt.Sprintf("limit nhắc tới loại '%s' không có trong grading", l.Grade.Value))
			continue
		}
		if g.Rank(l.Of.Value) < 0 {
			c.err("REF01", l.Of.Pos, subj, fmt.Sprintf("limit nhắc tới loại '%s' không có trong grading", l.Of.Value))
			continue
		}
		g.Limits = append(g.Limits, &Limit{Grade: l.Grade.Value, Of: l.Of.Value, Ratio: v, Pos: l.Pos})
	}
}

func pct(v float64) string { return fmtNum(v*100, 2) + "%" }

// ───────────────────────── measure ─────────────────────────

var freqRank = map[string]int{"day": 1, "week": 2, "month": 3, "quarter": 4, "year": 5}

func (c *checker) measureHeader(m *Measure) {
	b := m.decl
	subj := "measure " + m.Name
	set, rest := c.settings(b.Body, subj, "from", "every", "source", "evidence", "scope", "agg", "what", "basis", "note")
	c.noItems(rest, subj)
	m.Meta = c.meta(set, subj)
	m.at = map[string]syntax.Pos{}
	for k, s := range set {
		m.at[k] = s.Name.Pos
	}
	if b.Unit != nil {
		u, err := c.pkg.Units.FromExpr(b.Unit)
		if err != nil {
			c.err("SYN03", b.Unit.Pos, subj, err.Error())
		} else {
			m.Unit = u
		}
	}
	m.Input = true
	if s, ok := set["from"]; ok {
		if v, isId := ident(s.Value); isId && v == "input" {
			m.Input = true
		} else if name, isFeed, good := feedCall(s.Value); isFeed {
			m.Input = false
			if good {
				m.Feed = name
			} else {
				c.errh("TYP02", s.Value.Start(), subj, "feed nhận đúng một tên nguồn viết thường, dạng chuỗi", `vd: from = feed("giai_ngan")`)
			}
		} else {
			m.Input, m.From = false, s.Value
		}
	}
	if s, ok := set["source"]; ok {
		if v, isStr := strLit(s.Value); isStr && strings.TrimSpace(v) != "" {
			m.Source = v
		} else {
			c.err("TYP01", s.Value.Start(), subj, "source phải là chuỗi mô tả, vd source = \"Phần mềm kế toán\"")
		}
	}
	if s, ok := set["every"]; ok {
		v, _ := ident(s.Value)
		if freqRank[v] == 0 {
			c.err("REQ02", s.Value.Start(), subj, "every chỉ nhận: day | week | month | quarter | year")
		} else {
			m.Every = v
		}
	}
	m.Evidence = "none"
	if s, ok := set["evidence"]; ok {
		v, _ := ident(s.Value)
		if v != "required" && v != "optional" && v != "none" {
			c.err("SYN04", s.Value.Start(), subj, "evidence chỉ nhận: required | optional | none")
		} else {
			m.Evidence = v
		}
	}
	m.Scope = "org"
	if s, ok := set["scope"]; ok {
		v, _ := ident(s.Value)
		if v != "org" && v != "person" {
			c.err("SYN04", s.Value.Start(), subj, "scope chỉ nhận: org (số của cả tổ chức) | person (số của từng người)")
		} else {
			m.Scope = v
		}
	}
	m.PersonOnly = m.Scope == "person"
	m.Agg = "last"
	if s, ok := set["agg"]; ok {
		v, _ := ident(s.Value)
		switch {
		case v != "last" && v != "sum" && v != "mean" && v != "min" && v != "max":
			c.err("SYN04", s.Value.Start(), subj, "agg chỉ nhận: last (kỳ mới nhất) | sum (cộng các kỳ) | mean | min | max")
		case !m.Input && m.Feed == "":
			c.err("SYN04", s.Value.Start(), subj, "agg chỉ dùng cho measure nhập tay (from = input) hoặc lấy từ feed")
		default:
			m.Agg = v
		}
	}
	if m.Input {
		if m.Source == "" {
			c.errh("REQ01", m.Pos, subj, "measure nhập tay phải có source (ai đo, lấy từ đâu)", `vd: source = "Báo cáo của Sở GD&ĐT"`)
		}
		if _, given := set["every"]; m.Every == "" && !given {
			c.err("REQ02", m.Pos, subj, "thiếu every (bao lâu đo một lần)")
		}
	}
}

func (c *checker) measureFrom(m *Measure, visiting map[string]bool) {
	if m.state == 2 || m.From == nil {
		m.state = 2
		return
	}
	if m.state == 1 {
		return
	}
	m.state = 1
	en := &env{c: c, kind: eFormula, subj: "measure " + m.Name, measureCycle: visiting}
	t := c.typeOf(m.From, en)
	m.state = 2
	if en.person {
		m.PersonOnly = true
	}
	if t.K == TBad {
		return
	}
	if t.K != TNum {
		c.err("TYP01", m.From.Start(), en.subj, fmt.Sprintf("from phải cho ra một con số, nhưng cho ra %s", t))
		return
	}
	if !t.Dim.Equal(m.Unit.Dim) {
		c.errh("UNI02", m.From.Start(), en.subj, fmt.Sprintf("khai báo đơn vị %s nhưng from cho ra %s", m.Unit, displayDim(Unit{Dim: t.Dim})),
			"Vd tasks.where(done).count() có đơn vị task.")
	}
}

// ───────────────────────── KPI ─────────────────────────

var kpiSettings = []string{"formula", "unit", "direction", "levels", "scale", "score", "target", "review", "descriptions", "every", "evidence", "note", "source", "what", "basis"}

func (c *checker) kpiHeader(k *KPI) {
	b := k.decl
	subj := "kpi " + k.Name
	set, rest := c.settings(b.Body, subj, kpiSettings...)
	c.noItems(rest, subj)
	k.set = set
	k.at = map[string]syntax.Pos{}
	for n, s := range set {
		k.at[n] = s.Value.Start()
	}
	if s, ok := set["formula"]; ok {
		k.Formula = s.Value
	}
	if s, ok := set["direction"]; ok {
		v, _ := ident(s.Value)
		if v != "up" && v != "down" {
			c.err("SYN04", s.Value.Start(), subj, "direction chỉ nhận: up (càng cao càng tốt) | down (càng thấp càng tốt)")
		} else {
			k.Direction = v
		}
	}
	if s, ok := set["every"]; ok {
		v, _ := ident(s.Value)
		if freqRank[v] == 0 {
			c.err("REQ02", s.Value.Start(), subj, "every chỉ nhận: day | week | month | quarter | year")
		} else {
			k.Every = v
		}
	}
	if s, ok := set["evidence"]; ok {
		v, _ := ident(s.Value)
		if v != "required" && v != "optional" && v != "none" {
			c.err("SYN04", s.Value.Start(), subj, "evidence chỉ nhận: required | optional | none")
		} else {
			k.Evidence = v
		}
	}
	k.Meta = c.meta(set, subj)
	k.Note = k.Meta.Note
	if s, ok := set["source"]; ok {
		if v, isStr := strLit(s.Value); isStr {
			k.Source = v
		} else {
			c.err("TYP01", s.Value.Start(), subj, "source phải là chuỗi mô tả nguồn số liệu")
		}
	}
	if s, ok := set["descriptions"]; ok {
		l, isList := s.Value.(*syntax.ListLit)
		if !isList {
			c.err("TYP01", s.Value.Start(), subj, "descriptions là danh sách chuỗi [\"…\", \"…\"]")
		} else {
			for _, e := range l.Elems {
				if v, ok := strLit(e); ok {
					k.Descr = append(k.Descr, v)
				} else {
					c.err("TYP01", e.Start(), subj, "descriptions chỉ chứa chuỗi")
				}
			}
		}
	}
}

// inferKPI suy ra thứ nguyên của công thức (phát hiện tham chiếu vòng tròn).
func (c *checker) inferKPI(k *KPI, from *env) {
	if k.state == 2 {
		return
	}
	if k.state == 1 {
		return
	}
	k.state = 1
	defer func() { k.state = 2 }()
	if k.Formula == nil {
		return
	}
	en := &env{c: c, kind: eFormula, subj: "kpi " + k.Name, kpi: k, pkg: c.pkg}
	if k.owner != c.pkg {
		return
	}
	t := c.typeOf(k.Formula, en)
	k.PersonOnly = en.person
	if t.K == TBad {
		return
	}
	if t.K != TNum {
		c.err("TYP01", k.Formula.Start(), en.subj, fmt.Sprintf("formula phải cho ra một con số, nhưng cho ra %s", t))
		return
	}
	k.Dim, k.DimOK = t.Dim, true
}

func (c *checker) kpiScoring(k *KPI) {
	subj := "kpi " + k.Name
	set := k.set
	// đơn vị hiển thị
	if k.DimOK {
		if s, ok := set["unit"]; ok {
			ue, ok := unitExprOf(s.Value)
			if !ok {
				c.err("SYN03", s.Value.Start(), subj, "unit là một biểu thức đơn vị, vd unit = VND/vong hoặc unit = (minute/call)")
				return
			}
			u, err := c.pkg.Units.FromExpr(ue)
			if err != nil {
				c.err("SYN03", s.Value.Start(), subj, err.Error())
				return
			}
			if !u.Dim.Equal(k.Dim) {
				c.errh("UNI02", s.Value.Start(), subj, fmt.Sprintf("khai báo unit %s nhưng công thức cho ra %s", u, displayDim(Unit{Dim: k.Dim})),
					"Đơn vị được suy ra từ công thức; sửa công thức hoặc bỏ dòng unit.")
				return
			}
			k.Unit = u
		} else if k.Dim.Dimensionless() {
			k.Unit = builtinUnits["pct"]
		} else {
			k.Unit = Unit{k.Dim, 1, k.Dim.String()}
		}
	} else if _, ok := set["unit"]; ok && k.Formula == nil {
		c.err("SYN04", set["unit"].Value.Start(), subj, "unit chỉ có nghĩa khi KPI có formula")
	}
	// target
	if s, ok := set["target"]; ok {
		if v, isId := ident(s.Value); isId && v == "input" {
			k.TargetInput = true
		} else if k.DimOK {
			v, dim, ok := c.constEval(s.Value, &envConst{expect: &k.Unit})
			if ok {
				if !dim.Equal(k.Dim) {
					c.err("UNI03", s.Value.Start(), subj, fmt.Sprintf("target có đơn vị %s, KPI có đơn vị %s", displayDim(Unit{Dim: dim}), k.Unit))
				} else {
					k.Target = &v
				}
			}
		} else if k.Formula == nil {
			c.err("SYN04", s.Value.Start(), subj, "target chỉ có nghĩa khi KPI có formula")
		}
	}
	modes := 0
	_, hasLevels := set["levels"]
	_, hasScore := set["score"]
	_, hasReview := set["review"]
	for _, b := range []bool{hasLevels, hasScore, hasReview} {
		if b {
			modes++
		}
	}
	if modes == 0 {
		c.errh("REQ03", k.Pos, subj, "chưa có cách chấm điểm", "Thêm một trong: levels = [...] (chấm theo mức), score = <biểu thức theo value> hoặc review = { self: …, manager: … } (chấm tay).")
		return
	}
	if modes > 1 {
		c.err("SYN04", k.Pos, subj, "chỉ dùng MỘT cách chấm: levels, score hoặc review")
		return
	}
	if hasReview {
		k.Mode = "review"
		k.Review = c.review(set["review"].Value, subj)
		k.Scorable = k.Review != nil
		return
	}
	if k.Formula == nil {
		c.err("REQ04", k.Pos, subj, "thiếu formula (KPI chấm bằng levels/score phải có công thức)")
		return
	}
	if !k.DimOK {
		return
	}
	if hasScore {
		k.Mode = "score"
		k.ScoreExpr = set["score"].Value
		en := &env{c: c, kind: eScore, subj: subj, kpi: k, pkg: c.pkg}
		t := c.typeOf(k.ScoreExpr, en)
		if t.K == TBad {
			return
		}
		if t.K != TNum || !t.Dim.Dimensionless() {
			c.err("TYP01", k.ScoreExpr.Start(), subj, fmt.Sprintf("score phải ra một tỷ lệ không đơn vị (vd 95%%), nhưng ra %s", t))
			return
		}
		if !en.usedValue {
			c.errh("TYP01", k.ScoreExpr.Start(), subj, "score không dùng tới value — điểm sẽ không phụ thuộc kết quả thực tế", "Vd: score = min(value / target, 100%)")
			return
		}
		k.Scorable = true
		return
	}
	k.Mode = "levels"
	if s, ok := set["scale"]; ok {
		sc, ok := c.resolve(s.Value).(*Scale)
		if !ok {
			c.err("REF01", s.Value.Start(), subj, fmt.Sprintf("'%s' không phải một scale đã khai báo", syntax.ExprString(s.Value)))
			return
		}
		k.Scale = sc
	} else {
		all := c.allScales()
		if len(all) == 1 {
			k.Scale = all[0]
		} else if len(all) == 0 {
			c.errh("REQ04", k.Pos, subj, "KPI chấm theo levels cần một scale, nhưng chưa có scale nào", `Khai báo scale, hoặc import "nd335" (truyền kèm tệp của gói) và dùng scale = nd335.Muc5`)
			return
		} else {
			c.err("REQ04", k.Pos, subj, "có nhiều scale, cần ghi rõ scale = <tên>")
			return
		}
	}
	if len(k.Scale.Levels) < 2 {
		return
	}
	if k.Direction == "" {
		c.err("REQ04", k.Pos, subj, "KPI chấm theo levels cần direction = up | down")
		return
	}
	l, isList := set["levels"].Value.(*syntax.ListLit)
	if !isList {
		c.err("TYP01", set["levels"].Value.Start(), subj, "levels là danh sách ngưỡng [a, b, c, d]")
		return
	}
	need := len(k.Scale.Levels) - 1
	if len(l.Elems) != need {
		c.err("THR01", l.Lbrack, subj, fmt.Sprintf("có %d ngưỡng, scale %s có %d level nên cần đúng %d ngưỡng", len(l.Elems), k.Scale.Name, need+1, need))
		return
	}
	ok := true
	for _, e := range l.Elems {
		v, dim, good := c.constEval(e, &envConst{expect: &k.Unit, subj: subj})
		if !good {
			ok = false
			continue
		}
		if !dim.Equal(k.Dim) {
			c.err("UNI03", e.Start(), subj, fmt.Sprintf("ngưỡng %s có đơn vị %s, KPI có đơn vị %s", syntax.ExprString(e), displayDim(Unit{Dim: dim}), k.Unit))
			ok = false
			continue
		}
		k.Thresholds = append(k.Thresholds, v)
		k.ThrRaw = append(k.ThrRaw, syntax.ExprString(e))
	}
	if !ok {
		return
	}
	for i := 1; i < len(k.Thresholds); i++ {
		a, b := k.Thresholds[i-1], k.Thresholds[i]
		if (k.Direction == "up" && b <= a) || (k.Direction == "down" && b >= a) {
			want := map[string]string{"up": "tăng dần", "down": "giảm dần"}[k.Direction]
			c.errh("THR02", l.Lbrack, subj, fmt.Sprintf("direction = %s nên ngưỡng (từ mức thấp nhất đến cao nhất) phải %s, đang là [%s]", k.Direction, want, strings.Join(k.ThrRaw, ", ")),
				"Nếu càng thấp càng tốt thì direction = down.")
			return
		}
	}
	if k.Target != nil && k.Scale.Target > 0 {
		want := k.Thresholds[k.Scale.Target-1]
		if math.Abs(*k.Target-want) > 1e-9*math.Max(1, math.Abs(want)) {
			c.err("THR03", k.at["target"], subj, fmt.Sprintf("target khác ngưỡng vào level '%s' (%s)", k.Scale.Levels[k.Scale.Target].Name, k.ThrRaw[k.Scale.Target-1]))
		}
	}
	k.Scorable = true
	if msg := VerifyScoring(k); msg != "" {
		c.err("SCL03", l.Lbrack, subj, msg)
		k.Scorable = false
	}
}

func (c *checker) allScales() []*Scale {
	out := append([]*Scale(nil), c.pkg.Scales...)
	if len(out) > 0 {
		return out
	}
	for _, p := range c.pkg.Imports {
		out = append(out, p.Scales...)
	}
	return out
}

func unitExprOf(e syntax.Expr) (*syntax.UnitExpr, bool) {
	switch x := e.(type) {
	case *syntax.Ident:
		return &syntax.UnitExpr{Pos: x.Pos, Terms: []syntax.UnitTerm{{Pos: x.Pos, Name: x.Name, Pow: 1}}}, true
	case *syntax.ParenExpr:
		return unitExprOf(x.X)
	case *syntax.BinaryExpr:
		if x.Op != syntax.QUO && x.Op != syntax.MUL {
			return nil, false
		}
		l, ok1 := unitExprOf(x.X)
		r, ok2 := unitExprOf(x.Y)
		if !ok1 || !ok2 {
			return nil, false
		}
		out := &syntax.UnitExpr{Pos: l.Pos, Terms: append([]syntax.UnitTerm{}, l.Terms...)}
		for _, t := range r.Terms {
			if x.Op == syntax.QUO {
				t.Pow = -t.Pow
			}
			out.Terms = append(out.Terms, t)
		}
		return out, true
	case *syntax.NumberLit:
		if x.Raw == "1" && x.Unit == nil && !x.Percent {
			return &syntax.UnitExpr{Pos: x.Pos, Terms: []syntax.UnitTerm{{Pos: x.Pos, Name: "1", Pow: 1}}}, true
		}
		if x.Percent && x.Raw == "100%" {
			return nil, false
		}
	}
	return nil, false
}

var reviewRoles = map[string]string{"self": "tự đánh giá", "manager": "cấp trên trực tiếp", "superior": "cấp trên của tổ chức"}

func (c *checker) review(e syntax.Expr, subj string) *Review {
	m, ok := e.(*syntax.MapLit)
	if !ok {
		c.errh("TYP01", e.Start(), subj, "review có dạng { self: 30%, manager: 70% }", "")
		return nil
	}
	r := &Review{Weights: map[string]float64{}, Pos: m.Lbrace}
	total := 0.0
	bad := false
	for _, en := range m.Entries {
		if _, ok := reviewRoles[en.Key.Name]; !ok {
			c.errh("REQ05", en.Key.Pos, subj, fmt.Sprintf("vai trò đánh giá '%s' không có", en.Key.Name), "Các vai trò: self (tự đánh giá), manager (cấp trên trực tiếp), superior (cấp trên của tổ chức).")
			bad = true
			continue
		}
		if _, dup := r.Weights[en.Key.Name]; dup {
			c.err("SYN05", en.Key.Pos, subj, fmt.Sprintf("vai trò '%s' ghi hai lần", en.Key.Name))
			bad = true
			continue
		}
		v, dim, ok := c.constEval(en.Value, &envConst{expect: &pctUnit, subj: subj})
		if !ok {
			bad = true
			continue
		}
		if !dim.Dimensionless() || v < 0 {
			c.err("UNI03", en.Value.Start(), subj, "tỷ lệ của mỗi bên đánh giá ghi bằng %")
			bad = true
			continue
		}
		r.Roles = append(r.Roles, en.Key.Name)
		r.Weights[en.Key.Name] = v
		total += v
	}
	if bad {
		return nil
	}
	if math.Abs(total-1) > 1e-6 {
		var parts []string
		for _, role := range r.Roles {
			parts = append(parts, role+" "+pct(r.Weights[role]))
		}
		c.err("WGT04", m.Lbrace, subj, fmt.Sprintf("tổng tỷ lệ các bên đánh giá = %s (%s), phải đúng 100%%", pct(total), strings.Join(parts, " + ")))
		return nil
	}
	return r
}

// ───────────────────────── org & template ─────────────────────────

func (c *checker) eval(b *syntax.BlockDecl) {
	kind := "org"
	if b.Kind == syntax.TEMPLATE {
		kind = "template"
	}
	ev := &Eval{Kind: kind, Name: nameOf(b), Title: title(b.Title), Pos: b.Pos, Pkg: c.pkg.Name, Selector: b.Selector, locals: map[string]*KPI{}}
	subj := kind + " " + ev.Name
	if kind == "org" {
		if c.pkg.Org != nil {
			c.err("REF02", b.Pos, "", fmt.Sprintf("chỉ được có một org (đã có '%s')", c.pkg.Org.Name))
			return
		}
		if !c.declare(b.Name, ev, "org") {
			return
		}
		c.pkg.Org = ev
	} else {
		if !c.declare(b.Name, ev, "template") {
			return
		}
		c.pkg.Templates = append(c.pkg.Templates, ev)
	}
	allowed := []string{"grading", "watch", "subject"}
	if kind == "template" {
		allowed = append(allowed, "capped_by")
	}
	set, rest := c.settings(b.Body, subj, allowed...)
	if s, ok := set["grading"]; ok {
		g, ok := c.resolve(s.Value).(*Grading)
		if !ok {
			c.err("REF01", s.Value.Start(), subj, fmt.Sprintf("'%s' không phải một grading đã khai báo", syntax.ExprString(s.Value)))
		} else {
			ev.Grading = g
		}
	} else {
		c.errh("REQ04", b.Pos, subj, "thiếu grading (bảng xếp loại)", `vd: grading = nd335.XepLoai`)
	}
	if s, ok := set["capped_by"]; ok {
		if v, _ := ident(s.Value); v != "org" {
			c.err("SYN04", s.Value.Start(), subj, "capped_by chỉ nhận: org (xếp loại không cao hơn xếp loại của tổ chức)")
		} else {
			ev.CappedBy = "org"
		}
	}
	if s, ok := set["watch"]; ok {
		c.watch(ev, s.Value, subj)
	}
	if s, ok := set["subject"]; ok {
		if st, ok := c.resolve(s.Value).(*SubjectType); ok {
			ev.Subject, st.used = st, true
		} else {
			c.errh("REF01", s.Value.Start(), subj, fmt.Sprintf("'%s' không phải một subject đã khai báo", syntax.ExprString(s.Value)), `Khai báo loại đối tượng: subject truong "Trường" { what = "…" }`)
		}
	}
	if kind == "template" && b.Selector != nil {
		en := &env{c: c, kind: eSelector, subj: subj, pkg: c.pkg}
		t := c.typeOf(b.Selector, en)
		if t.K != TBad && t.K != TBool {
			c.err("TYP01", b.Selector.Start(), subj, fmt.Sprintf("điều kiện 'for' phải ra đúng/sai, nhưng ra %s", t))
		}
	}
	totalW := 0.0
	for _, it := range rest {
		pd, ok := it.(*syntax.BlockDecl)
		if !ok || pd.Kind != syntax.PART {
			c.errh("SYN04", it.Start(), subj, fmt.Sprintf("trong %s chỉ có grading%s, watch và các part", kind, map[bool]string{true: ", capped_by", false: ""}[kind == "template"]),
				"KPI đặt trong part: part ten \"Tiêu đề\" 70% { kpi … }")
			continue
		}
		p := c.part(ev, pd)
		if p != nil {
			for _, o := range ev.Parts {
				if o.Name == p.Name {
					c.err("REF02", pd.Pos, subj, fmt.Sprintf("part '%s' khai báo hai lần", p.Name))
				}
			}
			ev.Parts = append(ev.Parts, p)
			totalW += p.Weight
		}
	}
	if len(ev.Parts) == 0 {
		c.err("REQ04", b.Pos, subj, "chưa có part nào")
		return
	}
	if math.Abs(totalW-1) > 1e-6 {
		code := "WGT01"
		if kind == "template" {
			code = "WGT03"
		}
		var parts []string
		for _, p := range ev.Parts {
			parts = append(parts, p.Name+" "+pct(p.Weight))
		}
		c.err(code, b.Pos, subj, fmt.Sprintf("tổng trọng số các part = %s (%s), phải đúng 100%%", pct(totalW), strings.Join(parts, " + ")))
	}
	// tỷ trọng phần chấm tay
	q := 0.0
	for _, p := range ev.Parts {
		if p.Review != nil {
			q += p.Weight
			continue
		}
		for _, it := range p.Items {
			if it.KPI.Mode == "review" {
				q += p.Weight * it.Weight
			}
		}
	}
	if q > c.pkg.Policy.QualitativeMax+1e-6 {
		c.errh("QUA01", b.Pos, subj, fmt.Sprintf("phần chấm tay (review) chiếm %s tổng điểm, trần là %s", pct(q), pct(c.pkg.Policy.QualitativeMax)),
			"Đổi trần bằng policy { qualitative_max = … }.")
	}
}

// watch: chỉ báo theo dõi của org/template — tính và hiện giá trị, không vào điểm.
func (c *checker) watch(ev *Eval, e syntax.Expr, subj string) {
	l, isList := e.(*syntax.ListLit)
	if !isList {
		c.errh("TYP01", e.Start(), subj, "watch là danh sách KPI", "vd: watch = [ViecQuaHan, ViecSapDenHan]")
		return
	}
	for _, x := range l.Elems {
		k, ok := c.resolve(x).(*KPI)
		if !ok {
			c.err("REF01", x.Start(), subj, fmt.Sprintf("'%s' không phải một kpi đã khai báo", syntax.ExprString(x)))
			continue
		}
		k.used = true
		if k.Formula == nil {
			c.err("TYP01", x.Start(), subj, fmt.Sprintf("kpi '%s' không có formula nên không theo dõi được", k.Name))
			continue
		}
		if ev.Kind == "org" && k.PersonOnly {
			c.errh("CTX01", x.Start(), subj, fmt.Sprintf("kpi '%s' dùng dữ liệu của từng người, không dùng được trong org", k.Name), "Đặt chỉ báo này trong watch của template.")
			continue
		}
		dup := false
		for _, o := range ev.Watch {
			dup = dup || o == k
		}
		if dup {
			c.err("REF02", x.Start(), subj, fmt.Sprintf("kpi '%s' ghi hai lần trong watch", k.Name))
			continue
		}
		ev.Watch = append(ev.Watch, k)
	}
}

func (c *checker) part(ev *Eval, b *syntax.BlockDecl) *Part {
	p := &Part{Name: nameOf(b), Title: title(b.Title), Pos: b.Pos}
	subj := fmt.Sprintf("%s %s › part %s", ev.Kind, ev.Name, p.Name)
	if b.Weight != nil {
		v, dim, ok := c.constEval(b.Weight, &envConst{expect: &pctUnit, subj: subj})
		if ok {
			if !dim.Dimensionless() || v < 0 {
				c.err("UNI03", b.Weight.Start(), subj, "trọng số của part ghi bằng %, vd 30%")
			} else {
				p.Weight = v
			}
		}
	}
	set, rest := c.settings(b.Body, subj, "score", "review", "what", "basis", "note")
	p.Meta = c.meta(set, subj)
	for _, it := range rest {
		switch x := it.(type) {
		case *syntax.BlockDecl:
			if x.Kind != syntax.KPI {
				c.err("SYN04", x.Pos, subj, "trong part chỉ khai báo kpi (không lồng part)")
				continue
			}
			k := &KPI{Name: nameOf(x), Title: title(x.Title), Pos: x.Pos, Pkg: c.pkg.Name, decl: x, Local: true, owner: c.pkg}
			if _, clash := c.pkg.names[k.Name]; clash {
				c.err("REF02", x.Name.Pos, subj, fmt.Sprintf("kpi '%s' trùng tên với một khai báo cấp tệp", k.Name))
				continue
			}
			if _, dup := ev.locals[k.Name]; dup {
				c.err("REF02", x.Name.Pos, subj, fmt.Sprintf("kpi '%s' khai báo hai lần trong %s", k.Name, ev.Kind))
				continue
			}
			ev.locals[k.Name] = k
			c.kpiHeader(k)
			c.inferKPI(k, nil)
			c.kpiScoring(k)
			c.partItem(ev, p, k, x.Weight, x.Pos, subj)
		case *syntax.UseStmt:
			k, ok := c.resolve(x.Ref).(*KPI)
			if !ok {
				c.err("REF01", x.Ref.Start(), subj, fmt.Sprintf("'%s' không phải một kpi đã khai báo", syntax.ExprString(x.Ref)))
				continue
			}
			k.used = true
			c.partItem(ev, p, k, x.Weight, x.Pos, subj)
		default:
			c.err("SYN04", it.Start(), subj, "trong part chỉ có: score, review, kpi …, use …")
		}
	}
	if s, ok := set["review"]; ok {
		if len(p.Items) > 0 {
			c.err("SYN04", s.Name.Pos, subj, "part chấm tay (review) thì không chứa KPI; tách KPI sang part khác")
		} else {
			p.Review = c.review(s.Value, subj)
			c.checkRoles(ev, p.Review, s.Value.Start(), subj)
		}
	}
	if s, ok := set["score"]; ok {
		if p.Review != nil {
			c.err("SYN04", s.Name.Pos, subj, "part chấm tay (review) không có score")
		} else {
			p.Score = s.Value
			en := &env{c: c, kind: ePart, subj: subj, part: p, pkg: c.pkg}
			t := c.typeOf(p.Score, en)
			if t.K != TBad && (t.K != TNum || !t.Dim.Dimensionless()) {
				c.err("TYP01", p.Score.Start(), subj, fmt.Sprintf("score của part phải ra tỷ lệ không đơn vị, nhưng ra %s", t))
			}
		}
	}
	if p.Review == nil && len(p.Items) == 0 {
		if _, ok := set["review"]; !ok {
			c.errh("REQ03", b.Pos, subj, "part trống: không có KPI và không có review", "")
		}
	}
	// trọng số KPI trong part
	if len(p.Items) > 0 {
		kinds := map[string]bool{}
		for _, it := range p.Items {
			kinds[it.Kind] = true
		}
		delete(kinds, "equal")
		if len(kinds) > 1 || (kinds["pct"] && hasKind(p.Items, "equal")) {
			c.err("WGT05", b.Pos, subj, "trộn điểm quan trọng (weight 1..3) với trọng số % (hoặc có KPI thiếu weight) — chỉ dùng một kiểu")
		} else if kinds["pct"] {
			tot := 0.0
			for _, it := range p.Items {
				tot += it.Value
				it.Weight = it.Value
			}
			if math.Abs(tot-1) > 1e-6 {
				c.errh("WGT02", b.Pos, subj, fmt.Sprintf("tổng trọng số các KPI = %s, phải đúng 100%%", pct(tot)), mismatchHint(c.pkg.Policy))
				if c.pkg.Policy.WeightsMismatch == "normalize" && tot > 0 {
					for _, it := range p.Items {
						it.Weight = it.Value / tot
					}
				}
			}
		} else {
			tot := 0.0
			for _, it := range p.Items {
				if it.Kind == "equal" {
					it.Value = 1
				}
				tot += it.Value
			}
			for _, it := range p.Items {
				it.Weight = it.Value / tot
			}
		}
		if len(p.Items) > c.pkg.Policy.MaxKPIs {
			c.errh("WGT06", b.Pos, subj, fmt.Sprintf("%d KPI (> %d); KPI nhẹ nhất chỉ chiếm %s của part", len(p.Items), c.pkg.Policy.MaxKPIs, pct(minWeight(p.Items))),
				"Giữ ít KPI quan trọng; phần còn lại theo dõi riêng, không chấm điểm.")
		}
	}
	return p
}

func hasKind(items []*PartItem, k string) bool {
	for _, it := range items {
		if it.Kind == k {
			return true
		}
	}
	return false
}

func minWeight(items []*PartItem) float64 {
	m := 1.0
	for _, it := range items {
		m = math.Min(m, it.Weight)
	}
	return m
}

func mismatchHint(p *Policy) string {
	switch p.WeightsMismatch {
	case "normalize":
		return "policy weights_mismatch = normalize: trọng số được chia lại theo tổng thực tế."
	case "bonus", "as_is":
		return "policy weights_mismatch = " + p.WeightsMismatch + ": giữ nguyên trọng số, phần vượt 100% là điểm cộng."
	}
	return ""
}

func (c *checker) partItem(ev *Eval, p *Part, k *KPI, w syntax.Expr, pos syntax.Pos, subj string) {
	for _, it := range p.Items {
		if it.KPI == k {
			c.err("REF02", pos, subj, fmt.Sprintf("kpi '%s' xuất hiện hai lần trong part", k.Name))
			return
		}
	}
	it := &PartItem{KPI: k, Kind: "equal", Pos: pos}
	if w != nil {
		if n, ok := w.(*syntax.NumberLit); ok && !n.Percent && n.Unit == nil {
			it.Kind, it.Value = "points", n.Value
			if n.Value != 1 && n.Value != 2 && n.Value != 3 {
				c.err("WGT05", w.Start(), subj, fmt.Sprintf("điểm quan trọng phải là 1, 2 hoặc 3 (đang là %s); muốn dùng tỷ lệ thì ghi %%", n.Raw))
			}
		} else {
			v, dim, ok := c.constEval(w, nil)
			if ok {
				if !dim.Dimensionless() || v < 0 {
					c.err("UNI03", w.Start(), subj, "weight ghi bằng điểm 1..3 hoặc %")
				}
				it.Kind, it.Value = "pct", v
			}
		}
	}
	if ev.Kind == "org" && k.PersonOnly {
		c.errh("CTX01", pos, subj, fmt.Sprintf("kpi '%s' dùng dữ liệu của từng người (isOwner/isParticipant/isManaged hoặc measure scope = person), không dùng được trong org", k.Name),
			"Đặt KPI này trong template, hoặc bỏ các điều kiện theo người.")
	}
	if k.Review != nil {
		c.checkRoles(ev, k.Review, pos, subj)
	}
	p.Items = append(p.Items, it)
}

func (c *checker) checkRoles(ev *Eval, r *Review, pos syntax.Pos, subj string) {
	if r == nil {
		return
	}
	for _, role := range r.Roles {
		if ev.Kind == "org" && role == "manager" {
			c.errh("REQ05", pos, subj, "org không có 'manager'; tổ chức do 'superior' (cấp trên) và 'self' đánh giá", "")
		}
	}
}

// ───────────────────────── template chồng nhau ─────────────────────────

func titlesOf(e syntax.Expr) (map[string]bool, bool) {
	switch x := e.(type) {
	case *syntax.ParenExpr:
		return titlesOf(x.X)
	case *syntax.BinaryExpr:
		if l, ok := x.X.(*syntax.Ident); !ok || l.Name != "title" {
			return nil, false
		}
		out := map[string]bool{}
		switch x.Op {
		case syntax.EQL:
			s, ok := strLit(x.Y)
			if !ok {
				return nil, false
			}
			out[s] = true
		case syntax.IN:
			l, ok := x.Y.(*syntax.ListLit)
			if !ok {
				return nil, false
			}
			for _, e := range l.Elems {
				s, ok := strLit(e)
				if !ok {
					return nil, false
				}
				out[s] = true
			}
		default:
			return nil, false
		}
		return out, true
	}
	return nil, false
}

func (c *checker) templateOverlap() {
	ts := c.pkg.Templates
	for i := 0; i < len(ts); i++ {
		a, ok := titlesOf(ts[i].Selector)
		if !ok {
			continue
		}
		for j := i + 1; j < len(ts); j++ {
			b, ok := titlesOf(ts[j].Selector)
			if !ok {
				continue
			}
			for t := range a {
				if b[t] {
					c.errh("TPL01", ts[j].Pos, "template "+ts[j].Name, fmt.Sprintf("chức danh \"%s\" khớp cả template '%s' lẫn '%s'", t, ts[i].Name, ts[j].Name),
						"Mỗi người chỉ được đánh giá theo một template.")
					break
				}
			}
		}
	}
}

// ───────────────────────── không dùng tới ─────────────────────────

func (c *checker) unused() {
	for _, p := range c.pkg.Params {
		if !p.used {
			c.err("USE01", p.Pos, "param "+p.Name, "khai báo nhưng không dùng tới")
		}
	}
	for _, m := range c.pkg.Measures {
		if !m.used {
			c.err("USE01", m.Pos, "measure "+m.Name, "khai báo nhưng không KPI nào dùng")
		}
	}
	for _, k := range c.pkg.KPIs {
		if !k.used {
			c.err("USE01", k.Pos, "kpi "+k.Name, "khai báo nhưng không được dùng trong org/template nào (dùng: use "+k.Name+")")
		}
	}
	for _, d := range c.pkg.Docs {
		if !d.used {
			c.err("USE01", d.Pos, "doc "+d.Name, "khai báo nhưng không nơi nào lấy làm căn cứ (basis)")
		}
	}
	for _, st := range c.pkg.Subjects {
		if !st.used {
			c.err("USE01", st.Pos, "subject "+st.Name, "khai báo nhưng không org/template nào ghi subject = "+st.Name)
		}
	}
	// thiếu mô tả / căn cứ (policy require_basis)
	for _, k := range c.allKPIs() {
		if (k.used || k.Local) && (k.What == "" || len(k.Basis) == 0) {
			c.errh("DOC01", k.Pos, "kpi "+k.Name, missingMeta(k.Meta), `Thêm what = "…" (đo gì, viết cho người đọc) và basis = [Doc("vị trí")] (theo văn bản nào).`)
		}
	}
	for _, m := range c.pkg.Measures {
		if m.used && (m.What == "" || len(m.Basis) == 0) {
			c.errh("DOC01", m.Pos, "measure "+m.Name, missingMeta(m.Meta), `Thêm what = "…" và basis = [Doc("vị trí")].`)
		}
	}
	// tần suất
	for _, k := range c.allKPIs() {
		if k.Formula == nil || k.Every == "" {
			continue
		}
		visit := map[*Measure]bool{}
		var walk func(e syntax.Expr)
		walk = func(e syntax.Expr) {
			inspect(e, func(n syntax.Expr) {
				if m, ok := c.resolve(n).(*Measure); ok && !visit[m] {
					visit[m] = true
					if m.Every != "" && freqRank[k.Every] < freqRank[m.Every] {
						c.errh("FRQ01", k.at["every"], "kpi "+k.Name, fmt.Sprintf("đo mỗi %s nhưng measure '%s' chỉ có số liệu mỗi %s", k.Every, m.Name, m.Every), "")
					}
				}
			})
		}
		walk(k.Formula)
	}
}

func missingMeta(m Meta) string {
	switch {
	case m.What == "" && len(m.Basis) == 0:
		return "chưa ghi đo gì (what) và theo văn bản nào (basis)"
	case m.What == "":
		return "chưa ghi đo gì (what)"
	}
	return "chưa ghi theo văn bản nào (basis)"
}

func (c *checker) allKPIs() []*KPI {
	out := append([]*KPI(nil), c.pkg.KPIs...)
	evs := append([]*Eval(nil), c.pkg.Templates...)
	if c.pkg.Org != nil {
		evs = append(evs, c.pkg.Org)
	}
	for _, ev := range evs {
		for _, name := range sortedKeys(ev.locals) {
			out = append(out, ev.locals[name])
		}
	}
	return out
}

// inspect duyệt mọi nút con của biểu thức.
func inspect(e syntax.Expr, f func(syntax.Expr)) {
	if e == nil {
		return
	}
	f(e)
	switch x := e.(type) {
	case *syntax.UnaryExpr:
		inspect(x.X, f)
	case *syntax.BinaryExpr:
		inspect(x.X, f)
		inspect(x.Y, f)
	case *syntax.CallExpr:
		inspect(x.Fun, f)
		for _, a := range x.Args {
			inspect(a, f)
		}
	case *syntax.SelectorExpr:
		inspect(x.X, f)
	case *syntax.ParenExpr:
		inspect(x.X, f)
	case *syntax.ListLit:
		for _, a := range x.Elems {
			inspect(a, f)
		}
	case *syntax.MapLit:
		for _, en := range x.Entries {
			inspect(en.Value, f)
		}
	case *syntax.RangeExpr:
		inspect(x.Lo, f)
		inspect(x.Hi, f)
	}
}

// resolve tìm khai báo mà một tên (hoặc gói.tên) trỏ tới; nil nếu không có.
func (c *checker) resolve(e syntax.Expr) any {
	switch x := e.(type) {
	case *syntax.Ident:
		return c.pkg.names[x.Name]
	case *syntax.SelectorExpr:
		if id, ok := x.X.(*syntax.Ident); ok {
			if p, ok := c.pkg.Imports[id.Name]; ok {
				return p.names[x.Sel.Name]
			}
		}
	}
	return nil
}

// pctUnit: nơi chỉ nhận phần trăm (trọng số, thang, xếp loại) — số trơn ở đây là mơ hồ (UNI04).
var pctUnit = builtinUnits["pct"]
