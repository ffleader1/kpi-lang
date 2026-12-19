package syntax

import (
	"fmt"
	"strings"
)

// Format in cây cú pháp thành mã nguồn chuẩn (thụt lề bằng tab, không giữ chú thích).
// Dùng để kiểm thử: Parse(Format(Parse(x))) phải cho cùng cây.
func Format(f *File) string {
	var b strings.Builder
	if f.Package != nil {
		fmt.Fprintf(&b, "package %s\n", f.Package.Name)
	}
	if len(f.Imports) > 0 {
		b.WriteString("\n")
		for _, im := range f.Imports {
			if im.Name != nil {
				fmt.Fprintf(&b, "import %s %s\n", im.Name.Name, quote(im.Path))
			} else {
				fmt.Fprintf(&b, "import %s\n", quote(im.Path))
			}
		}
	}
	for _, d := range f.Decls {
		b.WriteString("\n")
		writeDecl(&b, d, 0)
		b.WriteString("\n")
	}
	return b.String()
}

func indent(b *strings.Builder, n int) { b.WriteString(strings.Repeat("\t", n)) }

func writeDecl(b *strings.Builder, d Decl, lvl int) {
	indent(b, lvl)
	switch x := d.(type) {
	case *UnitDecl:
		b.WriteString("unit ")
		for i, it := range x.Items {
			if i > 0 {
				b.WriteString(", ")
			}
			b.WriteString(it.Name.Name)
			if it.Title != nil {
				b.WriteString(" " + quote(it.Title.Value))
			}
			if it.Value != nil {
				b.WriteString(" = " + ExprString(it.Value))
			}
		}
	case *ParamDecl:
		b.WriteString("param " + x.Name.Name)
		if x.Title != nil {
			b.WriteString(" " + quote(x.Title.Value))
		}
		b.WriteString(" = " + ExprString(x.Default))
		if x.Range != nil {
			b.WriteString(" in " + ExprString(x.Range))
		}
		if x.Body != nil {
			writeBody(b, x.Body, lvl)
		}
	case *BlockDecl:
		writeBlockDecl(b, x, lvl)
	}
}

func writeBlockDecl(b *strings.Builder, x *BlockDecl, lvl int) {
	b.WriteString(x.Kind.String())
	if x.Name != nil {
		b.WriteString(" " + x.Name.Name)
	}
	if x.Title != nil {
		b.WriteString(" " + quote(x.Title.Value))
	}
	if x.Unit != nil {
		b.WriteString(" " + x.Unit.String())
	}
	if x.Weight != nil {
		if x.Kind == KPI {
			b.WriteString(" weight")
		}
		b.WriteString(" " + ExprString(x.Weight))
	}
	if x.Selector != nil {
		b.WriteString(" for " + ExprString(x.Selector))
	}
	if (x.Kind == DOC || x.Kind == SUBJECT) && x.Body == nil {
		return
	}
	writeBody(b, x.Body, lvl)
}

func writeBody(b *strings.Builder, body *Block, lvl int) {
	b.WriteString(" {\n")
	if body != nil {
		for _, it := range body.Items {
			writeItem(b, it, lvl+1)
		}
	}
	indent(b, lvl)
	b.WriteString("}")
}

func writeItem(b *strings.Builder, it Item, lvl int) {
	switch x := it.(type) {
	case *BlockDecl:
		indent(b, lvl)
		writeBlockDecl(b, x, lvl)
	case *Setting:
		indent(b, lvl)
		b.WriteString(x.Name.Name + " = " + ExprString(x.Value))
	case *UseStmt:
		indent(b, lvl)
		b.WriteString("use " + ExprString(x.Ref))
		if x.Weight != nil {
			b.WriteString(" weight " + ExprString(x.Weight))
		}
	case *LevelStmt:
		indent(b, lvl)
		b.WriteString("level " + quote(x.Title.Value) + " " + ExprString(x.Range))
		if x.Target {
			b.WriteString(" target")
		}
	case *GradeStmt:
		indent(b, lvl)
		b.WriteString(quote(x.Title.Value) + " " + x.Op.String() + " " + ExprString(x.Value))
	case *LimitStmt:
		indent(b, lvl)
		b.WriteString("limit " + quote(x.Grade.Value) + " <= " + ExprString(x.Ratio) + " of " + quote(x.Of.Value))
	}
	b.WriteString("\n")
}

// ExprString in một biểu thức (dạng chuẩn, giữ nguyên ngoặc của người viết).
func ExprString(e Expr) string {
	switch x := e.(type) {
	case nil:
		return ""
	case *Ident:
		return x.Name
	case *NumberLit:
		s := x.Raw
		if x.Unit != nil {
			if len(x.Unit.Terms) == 1 && x.Unit.Terms[0].Pow == 1 {
				s += " " + x.Unit.String()
			} else {
				s += " (" + x.Unit.String() + ")"
			}
		}
		return s
	case *StringLit:
		return quote(x.Value)
	case *BoolLit:
		if x.Value {
			return "true"
		}
		return "false"
	case *ListLit:
		var a []string
		for _, y := range x.Elems {
			a = append(a, ExprString(y))
		}
		return "[" + strings.Join(a, ", ") + "]"
	case *MapLit:
		var a []string
		for _, en := range x.Entries {
			a = append(a, en.Key.Name+": "+ExprString(en.Value))
		}
		return "{" + strings.Join(a, ", ") + "}"
	case *UnaryExpr:
		return x.Op.String() + ExprString(x.X)
	case *BinaryExpr:
		return ExprString(x.X) + " " + x.Op.String() + " " + ExprString(x.Y)
	case *CallExpr:
		var a []string
		for _, y := range x.Args {
			a = append(a, ExprString(y))
		}
		return ExprString(x.Fun) + "(" + strings.Join(a, ", ") + ")"
	case *SelectorExpr:
		return ExprString(x.X) + "." + x.Sel.Name
	case *ParenExpr:
		return "(" + ExprString(x.X) + ")"
	case *RangeExpr:
		return ExprString(x.Lo) + ".." + ExprString(x.Hi)
	}
	return "?"
}

// quote viết chuỗi theo cú pháp KPIL: chỉ thoát \n \t \\ \", giữ nguyên chữ Unicode.
func quote(s string) string {
	var b strings.Builder
	b.WriteByte('"')
	for _, r := range s {
		switch r {
		case '\n':
			b.WriteString(`\n`)
		case '\t':
			b.WriteString(`\t`)
		case '\\':
			b.WriteString(`\\`)
		case '"':
			b.WriteString(`\"`)
		default:
			b.WriteRune(r)
		}
	}
	b.WriteByte('"')
	return b.String()
}
