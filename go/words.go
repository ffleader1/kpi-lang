package kpil

import (
	"strings"

	"kpil/syntax"
)

// Words viết một công thức bằng lời thường (tiếng Việt) để người đọc hiểu KPI đo gì, vd
//
//	tasks.where(done && onTime).count() / tasks.where(!cancelled).count()
//	→ "số việc [đã xong và xong đúng hạn] / số việc [chưa huỷ]"
//
// Tên measure, param, kpi được thay bằng tiêu đề (nếu có). Kết quả giống hệt nhau ở mọi bản cài đặt
// (SPEC §12): IR ghi nó vào formula_words, báo cáo dùng nó làm nhãn của các số thành phần (terms).
func Words(pkg *Package, e syntax.Expr) string {
	w := &wordsCtx{pkg: pkg}
	return w.expr(e, false)
}

type wordsCtx struct {
	pkg *Package
}

// Nghĩa của các trường đúng/sai của một việc, và dạng phủ định của chúng.
var fieldWords = map[string]string{
	"done": "đã xong", "open": "còn mở", "cancelled": "đã huỷ", "paused": "tạm dừng",
	"onTime": "xong đúng hạn", "late": "xong trễ hạn", "overdue": "quá hạn", "key": "trọng điểm",
	"tagged": "có gắn NQ / NV quan trọng", "proof": "có minh chứng sản phẩm",
	"isOwner": "mình là người thực hiện chính", "isParticipant": "mình tham gia", "isManaged": "thuộc phạm vi mình quản lý",
	"type": "loại", "group": "nhóm", "unit": "phòng", "status": "trạng thái", "code": "mã việc",
	"errors": "số lỗi lớn", "delays": "số lần chậm", "weight": "hệ số", "daysLate": "số ngày trễ",
}

var notWords = map[string]string{
	"done": "chưa xong", "open": "không còn mở", "cancelled": "chưa huỷ", "paused": "không tạm dừng",
	"onTime": "không xong đúng hạn", "late": "không trễ hạn", "overdue": "không quá hạn", "key": "không trọng điểm",
	"tagged": "không gắn NQ / NV quan trọng", "proof": "chưa có minh chứng sản phẩm",
	"isOwner": "mình không là người thực hiện chính", "isParticipant": "mình không tham gia", "isManaged": "ngoài phạm vi mình quản lý",
}

var opWords = map[syntax.Kind]string{
	syntax.ADD: "+", syntax.SUB: "-", syntax.MUL: "×", syntax.QUO: "/",
	syntax.EQL: "là", syntax.NEQ: "khác", syntax.LSS: "<", syntax.LEQ: "≤", syntax.GTR: ">", syntax.GEQ: "≥",
	syntax.IN: "thuộc", syntax.LAND: "và", syntax.LOR: "hoặc",
}

func (w *wordsCtx) title(d any, name string) string {
	switch x := d.(type) {
	case *Param:
		if x.Title != "" {
			return x.Title
		}
	case *Measure:
		if x.Title != "" {
			return x.Title
		}
	case *KPI:
		if x.Title != "" {
			return x.Title
		}
	}
	return name
}

func (w *wordsCtx) lookup(e syntax.Expr) any {
	switch x := e.(type) {
	case *syntax.Ident:
		return w.pkg.names[x.Name]
	case *syntax.SelectorExpr:
		if id, ok := x.X.(*syntax.Ident); ok {
			if p, ok := w.pkg.Imports[id.Name]; ok {
				return p.names[x.Sel.Name]
			}
		}
	}
	return nil
}

// expr: row = đang ở trong where/sum/mean (tên trường của việc).
func (w *wordsCtx) expr(e syntax.Expr, row bool) string {
	switch x := e.(type) {
	case nil:
		return ""
	case *syntax.ParenExpr:
		return "(" + w.expr(x.X, row) + ")"
	case *syntax.Ident:
		if row {
			if s, ok := fieldWords[x.Name]; ok {
				return s
			}
		}
		switch x.Name {
		case "tasks":
			return "các việc"
		case "value":
			return "giá trị"
		case "target":
			return "mục tiêu"
		}
		return w.title(w.lookup(x), x.Name)
	case *syntax.SelectorExpr:
		if d := w.lookup(x); d != nil {
			return w.title(d, syntax.ExprString(x))
		}
		return syntax.ExprString(x)
	case *syntax.UnaryExpr:
		if x.Op == syntax.NOT {
			if id, ok := x.X.(*syntax.Ident); ok && row {
				if s, ok := notWords[id.Name]; ok {
					return s
				}
			}
			if id, ok := x.X.(*syntax.Ident); ok {
				return "không " + w.expr(id, row)
			}
			if _, ok := x.X.(*syntax.ParenExpr); ok {
				return "không " + w.expr(x.X, row)
			}
			return "không (" + w.expr(x.X, row) + ")"
		}
		return "-" + w.expr(x.X, row)
	case *syntax.BinaryExpr:
		return w.expr(x.X, row) + " " + opWords[x.Op] + " " + w.expr(x.Y, row)
	case *syntax.CallExpr:
		return w.call(x, row)
	case *syntax.ListLit:
		var a []string
		for _, el := range x.Elems {
			a = append(a, w.expr(el, row))
		}
		return "[" + strings.Join(a, ", ") + "]"
	}
	return syntax.ExprString(e)
}

func (w *wordsCtx) args(x *syntax.CallExpr, row bool) string {
	var a []string
	for _, el := range x.Args {
		a = append(a, w.expr(el, row))
	}
	return strings.Join(a, ", ")
}

func (w *wordsCtx) call(x *syntax.CallExpr, row bool) string {
	if sel, ok := x.Fun.(*syntax.SelectorExpr); ok && w.lookup(sel) == nil {
		set := w.set(sel.X)
		switch sel.Sel.Name {
		case "where":
			return set + " [" + w.args(x, true) + "]"
		case "count":
			return "số " + set
		case "sum":
			return "tổng " + w.args(x, true) + " của " + set
		case "mean":
			return "trung bình " + w.args(x, true) + " của " + set
		case "min":
			return "nhỏ nhất " + w.args(x, true) + " của " + set
		case "max":
			return "lớn nhất " + w.args(x, true) + " của " + set
		}
		return syntax.ExprString(x)
	}
	name := syntax.ExprString(x.Fun)
	switch name {
	case "tag":
		if len(x.Args) == 1 {
			if s, ok := strLit(x.Args[0]); ok {
				return "gắn " + s
			}
		}
	case "plan":
		return "kế hoạch " + w.args(x, row)
	case "prev":
		return "kỳ trước của " + w.args(x, row)
	case "min":
		return "nhỏ nhất của (" + w.args(x, row) + ")"
	case "max":
		return "lớn nhất của (" + w.args(x, row) + ")"
	case "mean":
		return "trung bình của (" + w.args(x, row) + ")"
	case "abs":
		return "|" + w.args(x, row) + "|"
	case "clamp":
		if len(x.Args) == 3 {
			return w.expr(x.Args[0], row) + " (giới hạn trong " + w.expr(x.Args[1], row) + ".." + w.expr(x.Args[2], row) + ")"
		}
	case "if":
		if len(x.Args) == 3 {
			return "(" + w.expr(x.Args[1], row) + " nếu " + w.expr(x.Args[0], row) + ", không thì " + w.expr(x.Args[2], row) + ")"
		}
	case "coalesce":
		var a []string
		for _, el := range x.Args {
			a = append(a, w.expr(el, row))
		}
		return strings.Join(a, ", nếu không có thì ")
	}
	return name + "(" + w.args(x, row) + ")"
}

// set: tên một tập việc, vd "việc [đã xong]".
func (w *wordsCtx) set(e syntax.Expr) string {
	switch x := e.(type) {
	case *syntax.Ident:
		if x.Name == "tasks" {
			return "việc"
		}
	case *syntax.ParenExpr:
		return w.set(x.X)
	case *syntax.CallExpr:
		if sel, ok := x.Fun.(*syntax.SelectorExpr); ok && sel.Sel.Name == "where" && w.lookup(sel) == nil {
			return w.set(sel.X) + " [" + w.args(x, true) + "]"
		}
	}
	return w.expr(e, false)
}
