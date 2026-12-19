package syntax

import (
	"fmt"
	"strconv"
	"strings"
)

// Parse phân tích một tệp. Luôn trả về *File (có thể dở dang) cùng danh sách lỗi cú pháp.
func Parse(file string, src []byte) (*File, []*Error) {
	p := &parser{lx: NewLexer(file, src), file: file}
	p.advance()
	f := p.parseFile()
	errs := append(p.lx.Errors, p.errs...)
	return f, errs
}

// ParseExpr phân tích một biểu thức đơn lẻ (dùng cho tham số truyền từ ngoài vào, test…).
func ParseExpr(file string, src string) (Expr, []*Error) {
	p := &parser{lx: NewLexer(file, []byte(src)), file: file}
	p.advance()
	x := p.parseExpr()
	if p.tok.Kind == SEMI && p.tok.Auto {
		p.advance()
	}
	if p.tok.Kind != EOF {
		p.errorf(p.tok.Pos, "thừa %s sau biểu thức", p.tok)
	}
	return x, append(p.lx.Errors, p.errs...)
}

const maxErrors = 50

type parser struct {
	prev   Pos // vị trí ngay sau từ tố vừa đọc
	lx     *Lexer
	file   string
	tok    Token
	errs   []*Error
	noUnit bool // không cho số nhận đơn vị theo sau (trong limit … of …)
}

type bailout struct{}

func (p *parser) advance() {
	if p.tok.End.IsValid() {
		p.prev = p.tok.End
	}
	p.tok = p.lx.Next()
}

// here là vị trí để báo lỗi "cần …": nếu dòng đã hết (từ tố hiện tại ở dòng sau, hoặc là dấu
// xuống dòng tự chèn) thì chỉ vào cuối dòng trước, nơi thực sự thiếu, thay vì đầu dòng sau.
func (p *parser) here() Pos {
	if p.prev.IsValid() && (p.tok.Pos.Line > p.prev.Line || (p.tok.Kind == SEMI && p.tok.Auto)) {
		return p.prev
	}
	return p.tok.Pos
}

func (p *parser) errorf(pos Pos, format string, a ...any) {
	// một lỗi cho mỗi vị trí là đủ; ký tự lạ thì bộ tách từ đã báo rồi
	if n := len(p.errs); n > 0 && p.errs[n-1].Pos == pos {
		return
	}
	if p.tok.Kind == ILLEGAL {
		return
	}
	p.errs = append(p.errs, &Error{"SYN02", pos, fmt.Sprintf(format, a...)})
	if len(p.errs) >= maxErrors {
		panic(bailout{})
	}
}

func (p *parser) expect(k Kind, where string) Token {
	t := p.tok
	if t.Kind != k {
		p.errorf(p.here(), "cần '%s' %s, nhưng gặp %s", k, where, t)
		return Token{Kind: k, Pos: t.Pos}
	}
	p.advance()
	return t
}

func (p *parser) got(k Kind) bool {
	if p.tok.Kind == k {
		p.advance()
		return true
	}
	return false
}

func (p *parser) isWord(w string) bool { return p.tok.Kind == IDENT && p.tok.Lit == w }

// peek trả từ tố ngay sau từ tố hiện tại (không tiêu thụ).
func (p *parser) peek() Token {
	save := *p.lx
	save.Errors = append([]*Error(nil), p.lx.Errors...)
	t := p.lx.Next()
	*p.lx = save
	return t
}

// soft trả loại từ khóa mềm nếu từ tố hiện tại mở đầu một khai báo, ngược lại ILLEGAL.
// Quy tắc: ở đầu một dòng (cấp tệp hoặc trong khối), một từ khóa mềm là từ khóa trừ khi ngay sau nó
// là '=' hoặc ':' — khi đó nó là tên thuộc tính (vd `unit = VND`, `grading = G`).
// Ở mọi chỗ khác (trong biểu thức) từ khóa mềm là tên bình thường.
func (p *parser) soft() Kind {
	if p.tok.Kind != IDENT {
		return ILLEGAL
	}
	k, ok := SoftKeywords[p.tok.Lit]
	if !ok {
		return ILLEGAL
	}
	switch p.peek().Kind {
	case ASSIGN, COLON:
		return ILLEGAL
	}
	return k
}

// sync bỏ qua tới hết dòng/khối hiện tại để tiếp tục tìm lỗi khác.
func (p *parser) sync() {
	depth := 0
	for {
		switch p.tok.Kind {
		case EOF:
			return
		case LBRACE, LPAREN, LBRACK:
			depth++
		case RBRACE, RPAREN, RBRACK:
			if depth == 0 {
				return
			}
			depth--
		case SEMI:
			if depth == 0 {
				p.advance()
				return
			}
		}
		p.advance()
	}
}

func (p *parser) endOfItem(where string) {
	switch p.tok.Kind {
	case SEMI:
		p.advance()
	case RBRACE, EOF:
	default:
		p.errorf(p.tok.Pos, "cần xuống dòng hoặc ';' sau %s, nhưng gặp %s", where, p.tok)
		p.sync()
	}
}

// ───────────────────────── tệp ─────────────────────────

func (p *parser) parseFile() (f *File) {
	f = &File{Path: p.file}
	defer func() {
		if r := recover(); r != nil {
			if _, ok := r.(bailout); !ok {
				panic(r)
			}
		}
	}()
	for p.tok.Kind == SEMI {
		p.advance()
	}
	if p.tok.Kind != PACKAGE {
		p.errorf(p.tok.Pos, "tệp KPIL phải bắt đầu bằng 'package <tên>', nhưng gặp %s", p.tok)
	} else {
		p.advance()
		if p.tok.Kind == IDENT {
			f.Package = &Ident{p.tok.Pos, p.tok.Lit}
			p.advance()
		} else {
			p.errorf(p.here(), "cần tên gói sau 'package', nhưng gặp %s", p.tok)
		}
		p.endOfItem("khai báo package")
	}
	for p.tok.Kind == SEMI {
		p.advance()
	}
	for p.tok.Kind == IMPORT {
		imp := &Import{Pos: p.tok.Pos}
		p.advance()
		if p.tok.Kind == IDENT && p.peek().Kind == STRING {
			imp.Name = &Ident{p.tok.Pos, p.tok.Lit}
			p.advance()
		}
		if p.tok.Kind == STRING {
			imp.Path = p.tok.Lit
			p.advance()
		} else {
			p.errorf(p.here(), "cần đường dẫn trong ngoặc kép sau 'import', vd import \"nd335\"")
		}
		f.Imports = append(f.Imports, imp)
		p.endOfItem("import")
		for p.tok.Kind == SEMI {
			p.advance()
		}
	}
	for p.tok.Kind != EOF {
		if p.tok.Kind == SEMI {
			p.advance()
			continue
		}
		start := p.tok.Pos
		if d := p.parseTopDecl(); d != nil {
			f.Decls = append(f.Decls, d)
		}
		if p.tok.Pos == start && p.tok.Kind != EOF {
			p.advance()
		}
	}
	return f
}

func (p *parser) parseTopDecl() Decl {
	if k := p.soft(); k != ILLEGAL {
		p.tok.Kind = k
	}
	switch p.tok.Kind {
	case UNIT:
		d := p.parseUnitDecl()
		p.endOfItem("khai báo unit")
		return d
	case PARAM:
		d := p.parseParamDecl()
		p.endOfItem("khai báo param")
		return d
	case MEASURE, KPI, SCALE, GRADING, ORG, TEMPLATE, POLICY, DOC, SUBJECT:
		d := p.parseBlockDecl()
		p.endOfItem("khối " + d.Kind.String())
		return d
	case PART:
		p.errorf(p.tok.Pos, "'part' chỉ được khai báo bên trong 'org' hoặc 'template'")
		p.parseBlockDecl()
		p.endOfItem("khối part")
		return nil
	case IMPORT:
		p.errorf(p.tok.Pos, "mọi 'import' phải đứng ngay sau dòng 'package', trước các khai báo khác")
		p.sync()
		return nil
	case PACKAGE:
		p.errorf(p.tok.Pos, "mỗi tệp chỉ có một dòng 'package'")
		p.sync()
		return nil
	case IDENT:
		if p.peek().Kind == ASSIGN {
			p.errorf(p.tok.Pos, "không được gán '%s = …' ở cấp tệp; khai báo tham số dùng 'param %s = …'", p.tok.Lit, p.tok.Lit)
		} else {
			p.errorf(p.tok.Pos, "không hiểu '%s' ở cấp tệp; cần một khai báo: unit, param, measure, kpi, scale, grading, org, template, policy, doc, subject", p.tok.Lit)
		}
		p.sync()
		return nil
	}
	if k := p.tok.Kind; k == RBRACE || k == RPAREN || k == RBRACK {
		p.errorf(p.tok.Pos, "thừa %s: không có gì đang mở để đóng", p.tok)
		p.advance()
	} else {
		p.errorf(p.tok.Pos, "cần một khai báo (unit, param, measure, kpi, scale, grading, org, template, policy, doc, subject), nhưng gặp %s", p.tok)
	}
	p.sync()
	return nil
}

func (p *parser) parseUnitDecl() *UnitDecl {
	d := &UnitDecl{Pos: p.tok.Pos}
	p.advance()
	for {
		if p.tok.Kind != IDENT {
			p.errorf(p.here(), "cần tên đơn vị sau 'unit', nhưng gặp %s", p.tok)
			p.sync()
			return d
		}
		it := &UnitItem{Name: &Ident{p.tok.Pos, p.tok.Lit}}
		p.advance()
		if p.tok.Kind == STRING {
			it.Title = &StringLit{p.tok.Pos, p.tok.Lit}
			p.advance()
		}
		if p.got(ASSIGN) {
			it.Value = p.parseAdd()
		}
		d.Items = append(d.Items, it)
		if !p.got(COMMA) {
			return d
		}
	}
}

func (p *parser) parseParamDecl() *ParamDecl {
	d := &ParamDecl{Pos: p.tok.Pos}
	p.advance()
	if p.tok.Kind != IDENT {
		p.errorf(p.here(), "cần tên tham số sau 'param', nhưng gặp %s", p.tok)
		p.sync()
		return d
	}
	d.Name = &Ident{p.tok.Pos, p.tok.Lit}
	p.advance()
	if p.tok.Kind == STRING {
		d.Title = &StringLit{p.tok.Pos, p.tok.Lit}
		p.advance()
	}
	p.expect(ASSIGN, "sau tên tham số (param ten = giá-trị-mặc-định)")
	d.Default = p.parseAdd()
	if p.got(IN) {
		d.Range = p.parseRange("khoảng hợp lệ của param")
	}
	if p.tok.Kind == LBRACE {
		d.Body = p.parseBlock(PARAM)
	}
	return d
}

func (p *parser) parseRange(where string) *RangeExpr {
	lo := p.parseAdd()
	p.expect(RANGE, "trong "+where+" (viết dạng thấp..cao)")
	hi := p.parseAdd()
	return &RangeExpr{lo, hi}
}

func (p *parser) parseBlockDecl() *BlockDecl {
	d := &BlockDecl{Pos: p.tok.Pos, Kind: p.tok.Kind}
	kw := p.tok.Kind
	p.advance()
	if kw != POLICY {
		if p.tok.Kind == IDENT {
			d.Name = &Ident{p.tok.Pos, p.tok.Lit}
			p.advance()
		} else {
			p.errorf(p.here(), "cần tên sau '%s', nhưng gặp %s", kw, p.tok)
		}
		switch kw {
		case MEASURE, KPI, ORG, TEMPLATE, PART, SCALE, GRADING, DOC, SUBJECT:
			if p.tok.Kind == STRING {
				d.Title = &StringLit{p.tok.Pos, p.tok.Lit}
				p.advance()
			}
		}
	}
	switch kw {
	case MEASURE:
		if p.tok.Kind == LBRACE {
			p.errorf(p.tok.Pos, "measure phải ghi đơn vị trước '{', vd: measure doanhThu \"Doanh thu\" VND { … }")
		} else {
			d.Unit = p.parseUnitExpr()
		}
	case KPI:
		if p.isWord("weight") {
			p.advance()
			d.Weight = p.parseAdd()
		}
	case PART:
		if p.tok.Kind == LBRACE {
			p.errorf(p.tok.Pos, "part phải có trọng số trước '{', vd: part chung \"Tiêu chí chung\" 30%% { … }")
		} else {
			d.Weight = p.parseAdd()
		}
	case TEMPLATE:
		if p.tok.Kind != FOR {
			p.errorf(p.tok.Pos, "template phải có điều kiện áp dụng: template Ten \"…\" for title in [\"CV\"] { … }")
		} else {
			p.advance()
			d.Selector = p.parseExpr()
		}
	}
	if (kw == DOC || kw == SUBJECT) && p.tok.Kind != LBRACE {
		return d // doc, subject không bắt buộc có thân
	}
	if p.tok.Kind != LBRACE {
		p.errorf(p.here(), "cần '{' để mở thân %s, nhưng gặp %s", kw, p.tok)
		p.sync()
		return d
	}
	d.Body = p.parseBlock(kw)
	return d
}

func (p *parser) parseBlock(owner Kind) *Block {
	b := &Block{Lbrace: p.tok.Pos}
	p.advance()
	for {
		for p.tok.Kind == SEMI {
			p.advance()
		}
		if p.tok.Kind == RBRACE {
			b.Rbrace = p.tok.Pos
			p.advance()
			return b
		}
		if p.tok.Kind == EOF {
			p.errorf(b.Lbrace, "khối %s mở ở đây chưa được đóng bằng '}'", owner)
			return b
		}
		start := p.tok.Pos
		if it := p.parseItem(owner); it != nil {
			b.Items = append(b.Items, it)
		}
		if p.tok.Pos == start && p.tok.Kind != RBRACE && p.tok.Kind != EOF {
			p.advance() // bảo đảm luôn tiến (từ tố lạc chỗ như ')' ']')
		}
	}
}

func (p *parser) parseItem(owner Kind) Item {
	if k := p.soft(); k != ILLEGAL {
		p.tok.Kind = k
	}
	switch p.tok.Kind {
	case KPI, PART:
		d := p.parseBlockDecl()
		p.endOfItem("khối " + d.Kind.String())
		return d
	case MEASURE, SCALE, GRADING, ORG, TEMPLATE, POLICY, DOC, SUBJECT, UNIT, PARAM, IMPORT, PACKAGE:
		p.errorf(p.tok.Pos, "'%s' chỉ được khai báo ở cấp tệp, không đặt trong khối %s", p.tok.Kind, owner)
		p.sync()
		return nil
	case USE:
		u := &UseStmt{Pos: p.tok.Pos}
		p.advance()
		u.Ref = p.parseQualIdent("sau 'use'")
		if p.isWord("weight") {
			p.advance()
			u.Weight = p.parseAdd()
		}
		p.endOfItem("use")
		return u
	case STRING:
		g := &GradeStmt{Title: &StringLit{p.tok.Pos, p.tok.Lit}}
		p.advance()
		switch p.tok.Kind {
		case GEQ, GTR, LSS, LEQ:
			g.Op, g.OpPos = p.tok.Kind, p.tok.Pos
			p.advance()
		default:
			p.errorf(p.tok.Pos, "dòng xếp loại cần dạng \"Tên loại\" >= 70%%, nhưng gặp %s", p.tok)
			p.sync()
			return nil
		}
		g.Value = p.parseAdd()
		p.endOfItem("dòng xếp loại")
		return g
	case IDENT:
		name := &Ident{p.tok.Pos, p.tok.Lit}
		if n := p.peek().Kind; (name.Name == "level" || name.Name == "limit") && n != ASSIGN && n != COLON {
			p.advance()
			if name.Name == "level" {
				return p.parseLevel(name.Pos)
			}
			return p.parseLimit(name.Pos)
		}
		p.advance()
		if p.tok.Kind != ASSIGN {
			if p.tok.Kind == COLON {
				p.errorf(p.tok.Pos, "thuộc tính viết bằng '=', không dùng ':' (vd %s = …)", name.Name)
			} else {
				p.errorf(p.here(), "cần '=' sau '%s' (thuộc tính viết dạng ten = giá-trị), nhưng gặp %s", name.Name, p.tok)
			}
			p.sync()
			return nil
		}
		p.advance()
		s := &Setting{Name: name, Value: p.parseExpr()}
		p.endOfItem("thuộc tính " + name.Name)
		return s
	}
	p.errorf(p.tok.Pos, "không hiểu %s trong khối %s", p.tok, owner)
	p.sync()
	return nil
}

func (p *parser) parseLevel(pos Pos) Item {
	l := &LevelStmt{Pos: pos, Title: &StringLit{p.tok.Pos, p.tok.Lit}}
	p.advance()
	l.Range = p.parseRange("mức điểm")
	if p.isWord("target") {
		l.Target = true
		p.advance()
	}
	p.endOfItem("level")
	return l
}

func (p *parser) parseLimit(pos Pos) Item {
	l := &LimitStmt{Pos: pos, Grade: &StringLit{p.tok.Pos, p.tok.Lit}}
	p.advance()
	p.expect(LEQ, "trong limit (limit \"Loại A\" <= 20% of \"Loại B\")")
	p.noUnit = true
	l.Ratio = p.parseAdd()
	p.noUnit = false
	if !p.isWord("of") {
		p.errorf(p.here(), "cần 'of' trong limit (limit \"Loại A\" <= 20%% of \"Loại B\"), nhưng gặp %s", p.tok)
		p.sync()
		return nil
	}
	p.advance()
	if p.tok.Kind != STRING {
		p.errorf(p.here(), "cần tên loại trong ngoặc kép sau 'of'")
		p.sync()
		return nil
	}
	l.Of = &StringLit{p.tok.Pos, p.tok.Lit}
	p.advance()
	p.endOfItem("limit")
	return l
}

func (p *parser) parseQualIdent(where string) Expr {
	if p.tok.Kind != IDENT {
		p.errorf(p.here(), "cần tên %s, nhưng gặp %s", where, p.tok)
		return &Ident{p.tok.Pos, "_"}
	}
	var x Expr = &Ident{p.tok.Pos, p.tok.Lit}
	p.advance()
	for p.tok.Kind == DOT {
		p.advance()
		if p.tok.Kind != IDENT {
			p.errorf(p.here(), "cần tên sau '.'")
			return x
		}
		x = &SelectorExpr{x, &Ident{p.tok.Pos, p.tok.Lit}}
		p.advance()
	}
	return x
}

// ───────────────────────── đơn vị ─────────────────────────

func (p *parser) parseUnitAtom(e *UnitExpr, sign int) {
	t := UnitTerm{Pos: p.tok.Pos, Pow: sign}
	switch p.tok.Kind {
	case IDENT:
		t.Name = p.tok.Lit
		p.advance()
	case NUMBER:
		if p.tok.Lit != "1" {
			p.errorf(p.tok.Pos, "trong đơn vị chỉ được dùng số 1 (không thứ nguyên), gặp %s", p.tok.Lit)
		}
		t.Name = "1"
		p.advance()
	default:
		p.errorf(p.here(), "cần tên đơn vị (vd VND, hour, vong), nhưng gặp %s", p.tok)
		return
	}
	if p.tok.Kind == CARET {
		p.advance()
		neg := p.got(SUB)
		if p.tok.Kind != NUMBER {
			p.errorf(p.here(), "cần số mũ nguyên sau '^'")
			return
		}
		n, err := strconv.Atoi(p.tok.Lit)
		if err != nil || n == 0 {
			p.errorf(p.tok.Pos, "số mũ phải là số nguyên khác 0")
		}
		if neg {
			n = -n
		}
		t.Pow *= n
		p.advance()
	}
	e.Terms = append(e.Terms, t)
}

func (p *parser) parseUnitExpr() *UnitExpr {
	if p.tok.Kind == LPAREN { // (VND/employee) — ngoặc tuỳ chọn
		p.advance()
		e := p.parseUnitExpr()
		p.expect(RPAREN, "để đóng đơn vị")
		return e
	}
	e := &UnitExpr{Pos: p.tok.Pos}
	p.parseUnitAtom(e, 1)
	for p.tok.Kind == QUO || p.tok.Kind == MUL {
		sign := 1
		if p.tok.Kind == QUO {
			sign = -1
		}
		p.advance()
		p.parseUnitAtom(e, sign)
	}
	return e
}

// ───────────────────────── biểu thức ─────────────────────────

func (p *parser) parseExpr() Expr { return p.parseBinary(1) }

// parseAdd: biểu thức không có so sánh/logic (dùng cho giá trị, trọng số, khoảng).
func (p *parser) parseAdd() Expr { return p.parseBinary(4) }

func precedence(k Kind) int {
	switch k {
	case LOR:
		return 1
	case LAND:
		return 2
	case EQL, NEQ, LSS, LEQ, GTR, GEQ, IN:
		return 3
	case ADD, SUB:
		return 4
	case MUL, QUO:
		return 5
	}
	return 0
}

func (p *parser) parseBinary(min int) Expr {
	x := p.parseUnary()
	for {
		prec := precedence(p.tok.Kind)
		if prec < min || prec == 0 {
			return x
		}
		op := p.tok
		p.advance()
		y := p.parseBinary(prec + 1)
		if prec == 3 {
			// so sánh không được nối chuỗi: a < b < c
			if b, ok := x.(*BinaryExpr); ok && precedence(b.Op) == 3 {
				p.errorf(op.Pos, "không nối liền hai phép so sánh; dùng && để ghép (vd a < b && b < c)")
			}
		}
		x = &BinaryExpr{X: x, OpPos: op.Pos, Op: op.Kind, Y: y}
	}
}

func (p *parser) parseUnary() Expr {
	switch p.tok.Kind {
	case SUB, NOT:
		op := p.tok
		p.advance()
		return &UnaryExpr{OpPos: op.Pos, Op: op.Kind, X: p.parseUnary()}
	case ADD:
		p.errorf(p.tok.Pos, "không dùng dấu '+' đứng trước một số")
		p.advance()
		return p.parseUnary()
	}
	return p.parsePostfix(p.parsePrimary())
}

func (p *parser) parsePostfix(x Expr) Expr {
	for {
		switch p.tok.Kind {
		case DOT:
			p.advance()
			if p.tok.Kind != IDENT {
				p.errorf(p.here(), "cần tên sau '.', nhưng gặp %s", p.tok)
				return x
			}
			x = &SelectorExpr{x, &Ident{p.tok.Pos, p.tok.Lit}}
			p.advance()
		case LPAREN:
			c := &CallExpr{Fun: x, Lparen: p.tok.Pos}
			p.advance()
			c.Args = p.parseList(RPAREN, "đối số")
			x = c
		default:
			return x
		}
	}
}

// parseList đọc các phần tử cách nhau bằng ',' cho tới dấu đóng; cho phép dấu phẩy cuối.
func (p *parser) parseList(close Kind, what string) []Expr {
	var out []Expr
	for {
		for p.tok.Kind == SEMI && p.tok.Auto {
			p.advance()
		}
		if p.tok.Kind == close {
			p.advance()
			return out
		}
		if p.tok.Kind == EOF {
			p.errorf(p.here(), "thiếu '%s' để đóng danh sách %s", close, what)
			return out
		}
		out = append(out, p.parseExpr())
		if p.tok.Kind == SEMI && p.tok.Auto {
			// xuống dòng sau phần tử: chấp nhận nếu dòng sau là dấu đóng
			at := p.tok.Pos
			for p.tok.Kind == SEMI && p.tok.Auto {
				p.advance()
			}
			if p.tok.Kind == EOF {
				p.errorf(at, "thiếu '%s' để đóng danh sách %s", close, what)
				return out
			}
			if p.tok.Kind != close && p.tok.Kind != COMMA {
				p.errorf(at, "thiếu ',' giữa các %s (khi xuống dòng, đặt ',' ở cuối dòng trước)", what)
				continue // coi như có dấu phẩy, đọc tiếp
			}
		}
		if p.tok.Kind == COMMA {
			p.advance()
			continue
		}
		if p.tok.Kind == close {
			p.advance()
			return out
		}
		p.errorf(p.here(), "cần ',' hoặc '%s' trong danh sách %s, nhưng gặp %s", close, what, p.tok)
		p.syncList(close)
		return out
	}
}

func (p *parser) syncList(close Kind) {
	depth := 0
	for p.tok.Kind != EOF {
		switch p.tok.Kind {
		case LPAREN, LBRACK, LBRACE:
			depth++
		case RPAREN, RBRACK, RBRACE:
			if depth == 0 {
				if p.tok.Kind == close {
					p.advance()
				}
				return
			}
			depth--
		}
		p.advance()
	}
}

func (p *parser) parsePrimary() Expr {
	t := p.tok
	switch t.Kind {
	case IDENT:
		p.advance()
		return &Ident{t.Pos, t.Lit}
	case TRUE, FALSE:
		p.advance()
		return &BoolLit{t.Pos, t.Kind == TRUE}
	case STRING:
		p.advance()
		return &StringLit{t.Pos, t.Lit}
	case PERCENT:
		p.advance()
		v, err := strconv.ParseFloat(t.Lit, 64)
		if err != nil {
			p.errorf(t.Pos, "số không hợp lệ %q", t.Lit)
		}
		return &NumberLit{Pos: t.Pos, Raw: t.Lit + "%", Value: v, Percent: true}
	case NUMBER:
		p.advance()
		v, err := strconv.ParseFloat(t.Lit, 64)
		if err != nil {
			p.errorf(t.Pos, "số không hợp lệ %q", t.Lit)
		}
		n := &NumberLit{Pos: t.Pos, Raw: t.Lit, Value: v}
		if !p.noUnit {
			switch p.tok.Kind {
			case IDENT:
				e := &UnitExpr{Pos: p.tok.Pos}
				p.parseUnitAtom(e, 1)
				n.Unit = e
			case LPAREN:
				p.advance()
				n.Unit = p.parseUnitExpr()
				p.expect(RPAREN, "để đóng đơn vị, vd 80000 (VND/employee)")
			}
		}
		return n
	case LPAREN:
		p.advance()
		x := p.parseExpr()
		p.expect(RPAREN, "để đóng ngoặc")
		return &ParenExpr{t.Pos, x}
	case LBRACK:
		p.advance()
		return &ListLit{t.Pos, p.parseList(RBRACK, "phần tử")}
	case LBRACE:
		return p.parseMap()
	}
	if (t.Kind == SEMI && t.Auto) || p.here() != t.Pos {
		p.errorf(p.here(), "biểu thức bị bỏ dở ở cuối dòng")
	} else {
		p.errorf(p.here(), "cần một biểu thức, nhưng gặp %s", t)
	}
	if t.Kind != SEMI && t.Kind != RBRACE && t.Kind != EOF && t.Kind != RPAREN && t.Kind != RBRACK {
		p.advance()
	}
	return &Ident{t.Pos, "_"}
}

func (p *parser) parseMap() Expr {
	m := &MapLit{Lbrace: p.tok.Pos}
	p.advance()
	for {
		for p.tok.Kind == SEMI && p.tok.Auto {
			p.advance()
		}
		if p.tok.Kind == RBRACE {
			p.advance()
			return m
		}
		if p.tok.Kind != IDENT {
			p.errorf(p.here(), "cần tên khóa trong { khóa: giá-trị }, nhưng gặp %s", p.tok)
			p.syncList(RBRACE)
			return m
		}
		e := &MapEntry{Key: &Ident{p.tok.Pos, p.tok.Lit}}
		p.advance()
		if p.tok.Kind == ASSIGN {
			p.errorf(p.tok.Pos, "trong { … } viết khóa: giá-trị (dùng ':' không dùng '=')")
			p.advance()
		} else {
			p.expect(COLON, "sau khóa '"+e.Key.Name+"'")
		}
		e.Value = p.parseExpr()
		m.Entries = append(m.Entries, e)
		for p.tok.Kind == SEMI && p.tok.Auto {
			p.advance()
			if p.tok.Kind != RBRACE {
				p.errorf(p.tok.Pos, "thiếu ',' giữa các cặp khóa: giá-trị")
			}
		}
		if p.got(COMMA) {
			continue
		}
		if p.tok.Kind == RBRACE {
			p.advance()
			return m
		}
		p.errorf(p.here(), "cần ',' hoặc '}' trong { … }, nhưng gặp %s", p.tok)
		p.syncList(RBRACE)
		return m
	}
}

// ───────────────────────── tiện ích ─────────────────────────

// UnitString in lại biểu thức đơn vị.
func (u *UnitExpr) String() string {
	if u == nil {
		return ""
	}
	var b strings.Builder
	for i, t := range u.Terms {
		if i > 0 {
			if t.Pow < 0 {
				b.WriteString("/")
			} else {
				b.WriteString("*")
			}
		} else if t.Pow < 0 {
			b.WriteString("1/")
		}
		b.WriteString(t.Name)
		if a := abs(t.Pow); a != 1 {
			fmt.Fprintf(&b, "^%d", a)
		}
	}
	return b.String()
}

func abs(n int) int {
	if n < 0 {
		return -n
	}
	return n
}
