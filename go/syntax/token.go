// Package syntax là phần đọc cú pháp của ngôn ngữ KPIL: từ tố (token), bộ tách từ (lexer),
// cây cú pháp (AST) và bộ phân tích cú pháp (parser).
package syntax

import "fmt"

// Pos là vị trí trong tệp nguồn; Line và Col bắt đầu từ 1, Col đếm theo ký tự (rune).
type Pos struct {
	File string `json:"file,omitempty" yaml:"file,omitempty"`
	Line int    `json:"line" yaml:"line"`
	Col  int    `json:"col" yaml:"col"`
}

func (p Pos) String() string {
	if p.File == "" {
		return fmt.Sprintf("%d:%d", p.Line, p.Col)
	}
	return fmt.Sprintf("%s:%d:%d", p.File, p.Line, p.Col)
}

// IsValid cho biết vị trí có thật không.
func (p Pos) IsValid() bool { return p.Line > 0 }

// Kind là loại từ tố.
type Kind int

const (
	ILLEGAL Kind = iota
	EOF

	IDENT   // tenDinhDanh
	NUMBER  // 12, 1.5, 1e9, 1_000_000
	PERCENT // 30%
	STRING  // "chuỗi"

	// toán tử và dấu
	ADD    // +
	SUB    // -
	MUL    // *
	QUO    // /
	NOT    // !
	LAND   // &&
	LOR    // ||
	EQL    // ==
	NEQ    // !=
	LSS    // <
	LEQ    // <=
	GTR    // >
	GEQ    // >=
	ASSIGN // =
	COLON  // :
	COMMA  // ,
	SEMI   // ; (cũng được tự chèn ở cuối dòng)
	DOT    // .
	RANGE  // ..
	CARET  // ^
	LPAREN // (
	RPAREN // )
	LBRACK // [
	RBRACK // ]
	LBRACE // {
	RBRACE // }

	keywordBeg
	PACKAGE
	IMPORT
	UNIT
	PARAM
	MEASURE
	KPI
	SCALE
	GRADING
	ORG
	TEMPLATE
	PART
	USE
	POLICY
	DOC
	SUBJECT
	FOR
	IN
	TRUE
	FALSE
	keywordEnd
)

var kindNames = map[Kind]string{
	ILLEGAL: "ký tự lạ", EOF: "hết tệp", IDENT: "tên", NUMBER: "số", PERCENT: "phần trăm", STRING: "chuỗi",
	ADD: "+", SUB: "-", MUL: "*", QUO: "/", NOT: "!", LAND: "&&", LOR: "||", EQL: "==", NEQ: "!=",
	LSS: "<", LEQ: "<=", GTR: ">", GEQ: ">=", ASSIGN: "=", COLON: ":", COMMA: ",", SEMI: ";", DOT: ".",
	RANGE: "..", CARET: "^", LPAREN: "(", RPAREN: ")", LBRACK: "[", RBRACK: "]", LBRACE: "{", RBRACE: "}",
	PACKAGE: "package", IMPORT: "import", UNIT: "unit", PARAM: "param", MEASURE: "measure", KPI: "kpi",
	SCALE: "scale", GRADING: "grading", ORG: "org", TEMPLATE: "template", PART: "part", USE: "use",
	POLICY: "policy", DOC: "doc", SUBJECT: "subject", FOR: "for", IN: "in", TRUE: "true", FALSE: "false",
}

func (k Kind) String() string {
	if s, ok := kindNames[k]; ok {
		return s
	}
	return fmt.Sprintf("token(%d)", int(k))
}

// Keywords là các từ khóa cứng (không bao giờ dùng làm tên).
var Keywords = map[string]Kind{"package": PACKAGE, "import": IMPORT, "for": FOR, "in": IN, "true": TRUE, "false": FALSE}

// SoftKeywords là từ khóa mềm: chỉ là từ khóa khi đứng đầu một khai báo (vd `unit vong`),
// còn lại vẫn dùng làm tên được (vd thuộc tính `unit`, `grading = …`).
var SoftKeywords = map[string]Kind{"unit": UNIT, "param": PARAM, "measure": MEASURE, "kpi": KPI, "scale": SCALE,
	"grading": GRADING, "org": ORG, "template": TEMPLATE, "part": PART, "use": USE, "policy": POLICY, "doc": DOC, "subject": SUBJECT}

// Token là một từ tố.
type Token struct {
	Kind Kind
	Lit  string // nội dung gốc (tên, số, chuỗi đã giải mã)
	Pos  Pos
	Auto bool // dấu ; được tự chèn do xuống dòng
	End  Pos  // vị trí ngay sau từ tố
}

func (t Token) String() string {
	switch t.Kind {
	case IDENT, NUMBER:
		return fmt.Sprintf("%s '%s'", t.Kind, t.Lit)
	case PERCENT:
		return fmt.Sprintf("phần trăm '%s%%'", t.Lit)
	case STRING:
		return fmt.Sprintf("chuỗi %q", t.Lit)
	case SEMI:
		if t.Auto {
			return "xuống dòng"
		}
	}
	return "'" + t.Kind.String() + "'"
}
