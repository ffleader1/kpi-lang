package syntax

import (
	"fmt"
	"strings"
	"unicode"
	"unicode/utf8"
)

// Error là một lỗi cú pháp kèm mã lỗi.
type Error struct {
	Code string // SYN01 (từ vựng) | SYN02 (cú pháp)
	Pos  Pos
	Msg  string
}

func (e *Error) Error() string { return fmt.Sprintf("%s: [%s] %s", e.Pos, e.Code, e.Msg) }

// Lexer tách mã nguồn thành từ tố. Giống Go: dấu ; được tự chèn ở cuối dòng nếu từ tố cuối
// dòng là tên, số, phần trăm, chuỗi, true/false, ')', ']' hoặc '}'.
type Lexer struct {
	file   string
	src    []byte
	off    int
	line   int
	col    int
	semi   bool // từ tố trước cho phép tự chèn ;
	Errors []*Error
}

func NewLexer(file string, src []byte) *Lexer {
	// bỏ BOM
	if len(src) >= 3 && src[0] == 0xEF && src[1] == 0xBB && src[2] == 0xBF {
		src = src[3:]
	}
	return &Lexer{file: file, src: src, line: 1, col: 1}
}

func (l *Lexer) pos() Pos { return Pos{l.file, l.line, l.col} }

func (l *Lexer) errorf(p Pos, format string, a ...any) {
	l.Errors = append(l.Errors, &Error{"SYN01", p, fmt.Sprintf(format, a...)})
}

func (l *Lexer) peek() (rune, int) {
	if l.off >= len(l.src) {
		return -1, 0
	}
	r, w := utf8.DecodeRune(l.src[l.off:])
	return r, w
}

func (l *Lexer) peekAt(k int) rune {
	off := l.off
	for i := 0; i < k; i++ {
		if off >= len(l.src) {
			return -1
		}
		_, w := utf8.DecodeRune(l.src[off:])
		off += w
	}
	if off >= len(l.src) {
		return -1
	}
	r, _ := utf8.DecodeRune(l.src[off:])
	return r
}

func (l *Lexer) next() rune {
	r, w := l.peek()
	if r == utf8.RuneError && w == 1 {
		l.errorf(l.pos(), "tệp không phải UTF-8 hợp lệ (byte lạ ở đây)")
	}
	if w == 0 {
		return -1
	}
	if r == utf8.RuneError && w == 1 {
		l.errorf(l.pos(), "byte không phải UTF-8 hợp lệ")
	}
	l.off += w
	if r == '\n' {
		l.line++
		l.col = 1
	} else {
		l.col++
	}
	return r
}

func isLetter(r rune) bool { return r == '_' || unicode.IsLetter(r) }
func isDigit(r rune) bool  { return r >= '0' && r <= '9' }

// Next trả từ tố kế tiếp.
func (l *Lexer) Next() Token {
	for {
		r, _ := l.peek()
		switch {
		case r == '\n':
			p := l.pos()
			l.next()
			if l.semi {
				l.semi = false
				return Token{Kind: SEMI, Lit: "\n", Pos: p, Auto: true, End: p}
			}
			continue
		case r == ' ' || r == '\t' || r == '\r':
			l.next()
			continue
		case r == '/' && l.peekAt(1) == '/':
			for {
				c, _ := l.peek()
				if c == '\n' || c == -1 {
					break
				}
				l.next()
			}
			continue
		case r == '/' && l.peekAt(1) == '*':
			p := l.pos()
			l.next()
			l.next()
			hadNL := false
			closed := false
			for {
				c := l.next()
				if c == -1 {
					break
				}
				if c == '\n' {
					hadNL = true
				}
				if c == '*' {
					if n, _ := l.peek(); n == '/' {
						l.next()
						closed = true
						break
					}
				}
			}
			if !closed {
				l.errorf(p, "chú thích /* chưa được đóng bằng */")
			}
			if hadNL && l.semi {
				l.semi = false
				return Token{Kind: SEMI, Lit: "\n", Pos: p, Auto: true, End: p}
			}
			continue
		}
		break
	}
	p := l.pos()
	r, _ := l.peek()
	if r == -1 {
		if l.semi {
			l.semi = false
			return Token{Kind: SEMI, Lit: "", Pos: p, Auto: true, End: p}
		}
		return Token{Kind: EOF, Pos: p, End: p}
	}
	tok := l.scan(p, r)
	tok.End = l.pos()
	switch tok.Kind {
	case IDENT, NUMBER, PERCENT, STRING, TRUE, FALSE, RPAREN, RBRACK, RBRACE:
		l.semi = true
	default:
		l.semi = false
	}
	return tok
}

func (l *Lexer) scan(p Pos, r rune) Token {
	switch {
	case isLetter(r):
		var b strings.Builder
		for {
			c, _ := l.peek()
			if !isLetter(c) && !unicode.IsDigit(c) {
				break
			}
			b.WriteRune(l.next())
		}
		s := b.String()
		if k, ok := Keywords[s]; ok {
			return Token{Kind: k, Lit: s, Pos: p}
		}
		return Token{Kind: IDENT, Lit: s, Pos: p}
	case isDigit(r) || (r == '.' && isDigit(l.peekAt(1))):
		return l.number(p)
	case r == '"':
		return l.str(p)
	}
	l.next()
	two := func(next rune, k2, k1 Kind) Token {
		if c, _ := l.peek(); c == next {
			l.next()
			return Token{Kind: k2, Lit: k2.String(), Pos: p}
		}
		return Token{Kind: k1, Lit: k1.String(), Pos: p}
	}
	switch r {
	case '+':
		return Token{Kind: ADD, Lit: "+", Pos: p}
	case '-':
		return Token{Kind: SUB, Lit: "-", Pos: p}
	case '*':
		return Token{Kind: MUL, Lit: "*", Pos: p}
	case '/':
		return Token{Kind: QUO, Lit: "/", Pos: p}
	case '^':
		return Token{Kind: CARET, Lit: "^", Pos: p}
	case '!':
		return two('=', NEQ, NOT)
	case '=':
		return two('=', EQL, ASSIGN)
	case '<':
		return two('=', LEQ, LSS)
	case '>':
		return two('=', GEQ, GTR)
	case '&':
		if c, _ := l.peek(); c == '&' {
			l.next()
			return Token{Kind: LAND, Lit: "&&", Pos: p}
		}
		l.errorf(p, "'&' đơn lẻ: phép VÀ viết là '&&'")
		return Token{Kind: LAND, Lit: "&&", Pos: p} // đọc tiếp như '&&' để không sinh lỗi dây chuyền
	case '|':
		if c, _ := l.peek(); c == '|' {
			l.next()
			return Token{Kind: LOR, Lit: "||", Pos: p}
		}
		l.errorf(p, "'|' đơn lẻ: phép HOẶC viết là '||'")
		return Token{Kind: LOR, Lit: "||", Pos: p}
	case ':':
		return Token{Kind: COLON, Lit: ":", Pos: p}
	case ',':
		return Token{Kind: COMMA, Lit: ",", Pos: p}
	case ';':
		return Token{Kind: SEMI, Lit: ";", Pos: p}
	case '.':
		return two('.', RANGE, DOT)
	case '(':
		return Token{Kind: LPAREN, Lit: "(", Pos: p}
	case ')':
		return Token{Kind: RPAREN, Lit: ")", Pos: p}
	case '[':
		return Token{Kind: LBRACK, Lit: "[", Pos: p}
	case ']':
		return Token{Kind: RBRACK, Lit: "]", Pos: p}
	case '{':
		return Token{Kind: LBRACE, Lit: "{", Pos: p}
	case '}':
		return Token{Kind: RBRACE, Lit: "}", Pos: p}
	case '%':
		l.errorf(p, "dấu %% phải đứng ngay sau một con số, vd 30%%")
		return Token{Kind: ILLEGAL, Lit: "%", Pos: p}
	case '×':
		l.errorf(p, "dùng '*' cho phép nhân (không dùng '×')")
		return Token{Kind: MUL, Lit: "*", Pos: p}
	case '÷':
		l.errorf(p, "dùng '/' cho phép chia (không dùng '÷')")
		return Token{Kind: QUO, Lit: "/", Pos: p}
	case '“', '”', '‘', '’':
		l.errorf(p, "dấu nháy cong %q: chuỗi phải dùng dấu nháy thẳng \"", r)
		if r == '“' { // đọc tiếp như một chuỗi tới dấu nháy đóng để không sinh lỗi dây chuyền
			var b strings.Builder
			for {
				c, _ := l.peek()
				if c == -1 || c == '\n' {
					break
				}
				l.next()
				if c == '”' || c == '"' {
					break
				}
				b.WriteRune(c)
			}
			return Token{Kind: STRING, Lit: b.String(), Pos: p}
		}
		return Token{Kind: ILLEGAL, Lit: string(r), Pos: p}
	}
	l.errorf(p, "ký tự không hợp lệ %q", r)
	return Token{Kind: ILLEGAL, Lit: string(r), Pos: p}
}

func (l *Lexer) number(p Pos) Token {
	var b strings.Builder
	digits := func() {
		last := rune(0)
		for {
			c, _ := l.peek()
			if c == '_' {
				if !isDigit(last) || !isDigit(l.peekAt(1)) {
					l.errorf(l.pos(), "dấu '_' trong số chỉ được đứng giữa hai chữ số")
				}
				l.next()
				last = c
				continue
			}
			if !isDigit(c) {
				return
			}
			b.WriteRune(l.next())
			last = c
		}
	}
	digits()
	if c, _ := l.peek(); c == '.' && isDigit(l.peekAt(1)) {
		b.WriteRune(l.next())
		digits()
	}
	if c, _ := l.peek(); c == 'e' || c == 'E' {
		n := l.peekAt(1)
		if isDigit(n) || ((n == '+' || n == '-') && isDigit(l.peekAt(2))) {
			b.WriteRune(l.next())
			if n == '+' || n == '-' {
				b.WriteRune(l.next())
			}
			digits()
		}
	}
	if c, _ := l.peek(); c == '%' {
		l.next()
		return Token{Kind: PERCENT, Lit: b.String(), Pos: p}
	}
	if c, _ := l.peek(); isLetter(c) || isDigit(c) {
		if (c == 'e' || c == 'E') && !isLetter(l.peekAt(1)) {
			l.errorf(l.pos(), "số mũ viết thiếu: sau 'e' cần chữ số (vd 1e9, 2.5e-3)")
		} else {
			// "5km" — bắt buộc có dấu cách để rõ ràng.
			l.errorf(l.pos(), "cần dấu cách giữa con số và đơn vị (vd: 5 km, không viết 5km)")
		}
	}
	return Token{Kind: NUMBER, Lit: b.String(), Pos: p}
}

func (l *Lexer) str(p Pos) Token {
	l.next() // "
	var b strings.Builder
	for {
		c, _ := l.peek()
		switch c {
		case -1, '\n':
			l.errorf(p, "chuỗi chưa được đóng bằng dấu \"")
			return Token{Kind: STRING, Lit: b.String(), Pos: p}
		case '"':
			l.next()
			return Token{Kind: STRING, Lit: b.String(), Pos: p}
		case '\\':
			ep := l.pos()
			l.next()
			e := l.next()
			switch e {
			case 'n':
				b.WriteRune('\n')
			case 't':
				b.WriteRune('\t')
			case '\\':
				b.WriteRune('\\')
			case '"':
				b.WriteRune('"')
			default:
				l.errorf(ep, "chuỗi thoát không hợp lệ '\\%c' (chỉ có \\n \\t \\\\ \\\")", e)
			}
		default:
			if c < 0x20 && c != '\t' {
				l.errorf(l.pos(), "ký tự điều khiển (mã %d) không được nằm trong chuỗi; xuống dòng viết \\n", c)
			}
			b.WriteRune(l.next())
		}
	}
}

// Tokenize trả toàn bộ từ tố (dùng cho test và công cụ).
func Tokenize(file string, src []byte) ([]Token, []*Error) {
	l := NewLexer(file, src)
	var out []Token
	for {
		t := l.Next()
		out = append(out, t)
		if t.Kind == EOF {
			break
		}
	}
	return out, l.Errors
}
