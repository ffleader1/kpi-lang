package kpil

// v4 (SPEC §17): hợp đồng với chương trình nhúng (Host, HOST01), chữ mô tả theo tham số
// ({tenThamSo} trong what / note, DOC02), nguồn số liệu tự động feed("…"), loại và thuộc tính
// của người (kind, attr("…")).

import (
	"fmt"
	"regexp"
	"slices"
	"strings"

	"kpil/syntax"
)

// Host: những gì chương trình nhúng (vd dashboard) thật sự gửi trong tệp số liệu. Truyền qua
// Options.Host thì trình kiểm tra báo HOST01 khi bộ KPI dùng thứ chương trình không gửi — lúc lưu
// bộ KPI, thay vì lúc chấm ra sai. nil = không kiểm tra (CLI, ví dụ, bộ kiểm thử).
type Host struct {
	// Trường của việc mà chương trình điền (tên như trong KPIL: done, onTime, proof, weight…).
	TaskFields []string `json:"task_fields" yaml:"task_fields"`
	// Có gửi số nhập tay theo từng kỳ con (measures.*.periods) không: cần cho agg = sum | mean | min | max.
	Periods bool `json:"periods" yaml:"periods"`
	// Tên các nguồn số liệu tự động chương trình gửi trong feeds: (vd "giai_ngan").
	Feeds []string `json:"feeds" yaml:"feeds"`
	// Thuộc tính của người chương trình gửi trong people[].attrs (vd "khoi").
	PersonAttrs []string `json:"person_attrs" yaml:"person_attrs"`
}

// noteField / noteAttr ghi lại trường việc, thuộc tính người mà gói dùng (cho HOST01).
func (p *Package) noteField(name string, pos syntax.Pos) {
	if p.usedFields == nil {
		p.usedFields = map[string]syntax.Pos{}
	}
	if _, ok := p.usedFields[name]; !ok {
		p.usedFields[name] = pos
	}
}

func (p *Package) noteAttr(name string, pos syntax.Pos) {
	if p.usedAttrs == nil {
		p.usedAttrs = map[string]syntax.Pos{}
	}
	if _, ok := p.usedAttrs[name]; !ok {
		p.usedAttrs[name] = pos
	}
}

// checkHost: HOST01 cho mỗi thứ gói (và các gói nó import) dùng mà chương trình nhúng không gửi.
func checkHost(pkg *Package, h *Host, d *Diags) {
	pkgs := []*Package{pkg}
	for _, a := range sortedKeys(pkg.Imports) {
		pkgs = append(pkgs, pkg.Imports[a])
	}
	for _, p := range pkgs {
		for _, f := range sortedKeys(p.usedFields) {
			if !slices.Contains(h.TaskFields, f) {
				d.add("HOST01", p.usedFields[f], "", fmt.Sprintf("bộ KPI dùng trường '%s' của việc nhưng chương trình nhúng không gửi trường này nên mọi việc sẽ coi như không có", f),
					"Sửa chương trình nhúng để gửi tasks[]."+f+", hoặc bỏ trường này khỏi công thức.")
			}
		}
		for _, a := range sortedKeys(p.usedAttrs) {
			if !slices.Contains(h.PersonAttrs, a) {
				d.add("HOST01", p.usedAttrs[a], "", fmt.Sprintf("template chọn người theo attr(%q) nhưng chương trình nhúng không gửi thuộc tính này", a),
					"Thuộc tính chương trình gửi: "+orNone(h.PersonAttrs)+".")
			}
		}
		for _, m := range p.Measures {
			if m.Feed != "" && !slices.Contains(h.Feeds, m.Feed) {
				d.add("HOST01", m.Pos, "measure "+m.Name, fmt.Sprintf("measure '%s' lấy số từ feed(%q) nhưng chương trình nhúng không có nguồn này", m.Name, m.Feed),
					"Nguồn chương trình có: "+orNone(h.Feeds)+".")
			}
			if (m.Input || m.Feed != "") && m.Agg != "last" && !h.Periods {
				d.add("HOST01", m.Pos, "measure "+m.Name, fmt.Sprintf("measure '%s' có agg = %s nhưng chương trình nhúng chỉ gửi số kỳ mới nhất (không gửi periods) nên sẽ chỉ tính kỳ cuối", m.Name, m.Agg),
					"Sửa chương trình nhúng để gửi số từng kỳ (periods), hoặc dùng agg = last.")
			}
		}
	}
}

func orNone(xs []string) string {
	if len(xs) == 0 {
		return "(không có)"
	}
	return strings.Join(xs, ", ")
}

// ───────────────────────── chữ mô tả theo tham số ─────────────────────────

// v5: giá trị kind / map của subject.
var reSubjectKey = regexp.MustCompile(`^[a-z][a-z0-9_-]*$`)

var reInterp = regexp.MustCompile(`\{([A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)?)\}`)

// paramByRef: "mucTieu" (tham số của gói) hoặc "nd335.mucTruMoiLoi" (của gói được import).
func (p *Package) paramByRef(ref string) *Param {
	if alias, name, ok := strings.Cut(ref, "."); ok {
		if ip := p.Imports[alias]; ip != nil {
			if x, ok := ip.names[name].(*Param); ok {
				return x
			}
		}
		return nil
	}
	x, _ := p.names[ref].(*Param)
	return x
}

// ParamText: giá trị đang dùng của tham số như người đọc thấy ("25%", "2 day", "có" / "không").
func ParamText(pr *Param) string {
	if pr.Bool {
		if pr.BoolValue {
			return "có"
		}
		return "không"
	}
	return pr.Raw
}

func interpText(src string, p *Package) string {
	return reInterp.ReplaceAllStringFunc(src, func(m string) string {
		if pr := p.paramByRef(m[1 : len(m)-1]); pr != nil {
			return ParamText(pr)
		}
		return m
	})
}

// checkInterp: mọi {…} trong what / note phải là tên một tham số (REF01).
func (c *checker) checkInterp(text string, pos syntax.Pos, subj, key string) {
	for _, m := range reInterp.FindAllStringSubmatch(text, -1) {
		if c.pkg.paramByRef(m[1]) == nil {
			c.errh("REF01", pos, subj, fmt.Sprintf("{%s} trong %s không phải tên một tham số (param)", m[1], key),
				"Trong what / note, {ten} được thay bằng giá trị đang dùng của tham số ten (vd {mucTieu}, {nd335.mucTruMoiLoi}).")
		}
	}
}

func (m *Meta) interp(p *Package) {
	if m.whatSrc != "" {
		m.What = interpText(m.whatSrc, p)
	}
	if m.noteSrc != "" {
		m.Note = interpText(m.noteSrc, p)
	}
}

// interpolate thay {tham số} trong what / note của mọi khai báo bằng giá trị đang dùng (sau khi
// đã nhận tham số truyền từ ngoài). Gói được import cũng thay lại, vì tham số của nó có thể bị
// ghi đè từ gói chính (nd335.mucTruMoiLoi).
func interpolate(pkg *Package) {
	for _, a := range sortedKeys(pkg.Imports) {
		interpolate(pkg.Imports[a])
	}
	for _, x := range pkg.Params {
		x.Meta.interp(pkg)
	}
	for _, x := range pkg.Measures {
		x.Meta.interp(pkg)
	}
	for _, x := range pkg.KPIs {
		x.Meta.interp(pkg)
		x.Note = x.Meta.Note // KPI có trường Note riêng (bản sao của Meta.Note), IR đọc trường này
	}
	for _, x := range pkg.Subjects {
		x.Meta.interp(pkg)
	}
	evs := append([]*Eval{}, pkg.Templates...)
	if pkg.Org != nil {
		evs = append(evs, pkg.Org)
	}
	for _, ev := range evs {
		for _, pt := range ev.Parts {
			pt.Meta.interp(pkg)
		}
		for _, k := range ev.locals {
			k.Meta.interp(pkg)
			k.Note = k.Meta.Note
		}
	}
}

// docLiterals: DOC02 — what / note của một KPI ghi cứng giá trị mặc định của một tham số mà công
// thức hay score của KPI đó dùng (vd "trừ 25%" khi công thức dùng mucTruMoiLoi = 25%). Đổi tham số
// thì chữ sai; viết {mucTruMoiLoi} để chữ đổi theo.
func (c *checker) docLiterals() {
	var ks []*KPI
	ks = append(ks, c.pkg.KPIs...)
	evs := append([]*Eval{}, c.pkg.Templates...)
	if c.pkg.Org != nil {
		evs = append(evs, c.pkg.Org)
	}
	for _, ev := range evs {
		for _, n := range sortedKeys(ev.locals) {
			ks = append(ks, ev.locals[n])
		}
	}
	for _, k := range ks {
		var params []*Param
		seen := map[*Param]bool{}
		visit := func(e syntax.Expr) {
			if pr, ok := c.resolve(e).(*Param); ok && !pr.Bool && !seen[pr] && pr.defRaw != "" {
				seen[pr] = true
				params = append(params, pr)
			}
		}
		walkExpr(k.Formula, visit)
		walkExpr(k.ScoreExpr, visit)
		for _, pr := range params {
			re := regexp.MustCompile(`(^|[^0-9.,])` + regexp.QuoteMeta(pr.defRaw) + `($|[^0-9])`)
			for _, t := range []struct {
				src string
				pos syntax.Pos
				key string
			}{{k.whatSrc, k.whatPos, "what"}, {k.noteSrc, k.notePos, "note"}} {
				if t.src != "" && re.MatchString(t.src) {
					ref := pr.Name
					if pr.owner != nil && pr.owner != c.pkg {
						for a, ip := range c.pkg.Imports {
							if ip == pr.owner {
								ref = a + "." + pr.Name
							}
						}
					}
					c.d.add("DOC02", t.pos, "kpi "+k.Name, fmt.Sprintf("%s ghi cứng %s, là giá trị của tham số %s mà KPI dùng: đổi tham số thì chữ này sai", t.key, pr.defRaw, ref),
						"Viết {"+ref+"} thay cho "+pr.defRaw+": chữ sẽ theo giá trị đang dùng.")
				}
			}
		}
	}
}

// walkExpr gọi f trên mọi tên (Ident, a.b) trong biểu thức.
func walkExpr(e syntax.Expr, f func(syntax.Expr)) {
	switch x := e.(type) {
	case nil:
	case *syntax.Ident:
		f(x)
	case *syntax.SelectorExpr:
		f(x)
		walkExpr(x.X, f)
	case *syntax.CallExpr:
		walkExpr(x.Fun, f)
		for _, a := range x.Args {
			walkExpr(a, f)
		}
	case *syntax.BinaryExpr:
		walkExpr(x.X, f)
		walkExpr(x.Y, f)
	case *syntax.UnaryExpr:
		walkExpr(x.X, f)
	case *syntax.ParenExpr:
		walkExpr(x.X, f)
	case *syntax.ListLit:
		for _, el := range x.Elems {
			walkExpr(el, f)
		}
	}
}

// feedCall: from = feed("giai_ngan"). isFeed = có gọi feed; ok = đúng dạng (một tên chuỗi).
var reFeedName = regexp.MustCompile(`^[a-z][a-z0-9_]*$`)

func feedCall(e syntax.Expr) (name string, isFeed, ok bool) {
	call, isCall := e.(*syntax.CallExpr)
	if !isCall {
		return "", false, false
	}
	id, isId := call.Fun.(*syntax.Ident)
	if !isId || id.Name != "feed" {
		return "", false, false
	}
	if len(call.Args) != 1 {
		return "", true, false
	}
	s, isStr := strLit(call.Args[0])
	if !isStr || !reFeedName.MatchString(s) {
		return "", true, false
	}
	return s, true, true
}
