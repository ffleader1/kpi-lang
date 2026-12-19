package kpil

import (
	"fmt"
	"io"
	"sort"
	"strings"

	"kpil/syntax"
)

// Severity là mức độ của một chẩn đoán.
type Severity int

const (
	Off Severity = iota
	Info
	Warning
	Error
)

func (s Severity) String() string {
	switch s {
	case Error:
		return "LỖI"
	case Warning:
		return "CẢNH BÁO"
	case Info:
		return "GHI CHÚ"
	}
	return "TẮT"
}

// Key là tên mức độ dùng trong policy và JSON/YAML.
func (s Severity) Key() string {
	switch s {
	case Error:
		return "error"
	case Warning:
		return "warning"
	case Info:
		return "info"
	}
	return "off"
}

func parseSeverity(s string) (Severity, bool) {
	switch s {
	case "error":
		return Error, true
	case "warning":
		return Warning, true
	case "info":
		return Info, true
	case "off":
		return Off, true
	}
	return Off, false
}

// Diagnostic là một thông báo của trình kiểm tra.
type Diagnostic struct {
	Code     string     `json:"code" yaml:"code"`
	Severity Severity   `json:"-" yaml:"-"`
	Sev      string     `json:"severity" yaml:"severity"`
	Pos      syntax.Pos `json:"pos" yaml:"pos"`
	Subject  string     `json:"subject,omitempty" yaml:"subject,omitempty"`
	Message  string     `json:"message" yaml:"message"`
	Hint     string     `json:"hint,omitempty" yaml:"hint,omitempty"`
	// Ref (v3): chẩn đoán số liệu khi chấm (DAT01–DAT04) chỉ tới cái gì, để chương trình nhúng
	// tự viết lại bằng lời và chỉ chỗ sửa mà không phải tách chữ trong message. Xem SPEC §13.1.
	Ref *Ref `json:"ref,omitempty" yaml:"ref,omitempty"`
}

// Ref: thứ mà một chẩn đoán số liệu (hoặc ghi chú của một KPI khi chấm) nói tới.
type Ref struct {
	// measure | review | target | tasks | expr
	Kind string `json:"kind" yaml:"kind"`
	// measure: tên measure; review: tên part hoặc KPI chấm tay; target: tên KPI; expr: biểu thức
	Name string `json:"name,omitempty" yaml:"name,omitempty"`
	// tiêu đề (tiếng Việt) của measure / part / KPI đó
	Title string `json:"title,omitempty" yaml:"title,omitempty"`
	// measure: actual | plan | prev; review: các vai trò thiếu hoặc sai ("self, superior")
	Field string `json:"field,omitempty" yaml:"field,omitempty"`
	// measure ghi theo kỳ: kỳ thiếu minh chứng hoặc số sai
	Period string `json:"period,omitempty" yaml:"period,omitempty"`
	// KPI đang chấm khi gặp (KPI đầu tiên, nếu nhiều KPI cùng gặp một chẩn đoán)
	KPI      string `json:"kpi,omitempty" yaml:"kpi,omitempty"`
	KPITitle string `json:"kpi_title,omitempty" yaml:"kpi_title,omitempty"`
}

func (d Diagnostic) String() string {
	s := fmt.Sprintf("%s: %s [%s] ", shortPos(d.Pos), d.Severity, d.Code)
	if d.Subject != "" {
		s += d.Subject + ": "
	}
	return s + d.Message
}

func shortPos(p syntax.Pos) string {
	f := p.File
	if i := strings.LastIndexAny(f, `/\`); i >= 0 {
		f = f[i+1:]
	}
	if p.Line == 0 {
		if f == "" {
			return "-"
		}
		return f
	}
	return fmt.Sprintf("%s:%d:%d", f, p.Line, p.Col)
}

// Diags gom chẩn đoán và áp mức độ theo policy.
type Diags struct {
	List   []Diagnostic
	policy *Policy
}

func (d *Diags) add(code string, pos syntax.Pos, subject, msg, hint string) {
	d.addRef(code, pos, subject, msg, hint, nil)
}

func (d *Diags) addRef(code string, pos syntax.Pos, subject, msg, hint string, ref *Ref) {
	sev := Error
	r, ok := ruleByCode[code]
	if ok {
		sev = r.Default
	}
	if d.policy != nil && ok && r.Policy != "" {
		if s, set := d.policy.sev[r.Policy]; set {
			sev = s
		}
	}
	if sev == Off {
		return
	}
	d.List = append(d.List, Diagnostic{Code: code, Severity: sev, Sev: sev.Key(), Pos: pos, Subject: subject, Message: msg, Hint: hint, Ref: ref})
}

// Count đếm số chẩn đoán ở một mức.
func (d *Diags) Count(s Severity) int {
	n := 0
	for _, x := range d.List {
		if x.Severity == s {
			n++
		}
	}
	return n
}

// Sort xếp theo tệp, dòng, cột.
func (d *Diags) Sort() {
	sort.SliceStable(d.List, func(i, j int) bool {
		a, b := d.List[i].Pos, d.List[j].Pos
		if a.File != b.File {
			return a.File < b.File
		}
		if a.Line != b.Line {
			return a.Line < b.Line
		}
		return a.Col < b.Col
	})
}

// Print in theo nhóm mã, mỗi nhóm tối đa 8 dòng (full = in hết).
func (d *Diags) Print(w io.Writer, full bool) {
	type key struct {
		sev  Severity
		code string
	}
	groups := map[key][]Diagnostic{}
	var keys []key
	for _, x := range d.List {
		k := key{x.Severity, x.Code}
		if _, ok := groups[k]; !ok {
			keys = append(keys, k)
		}
		groups[k] = append(groups[k], x)
	}
	sort.SliceStable(keys, func(i, j int) bool {
		if keys[i].sev != keys[j].sev {
			return keys[i].sev > keys[j].sev
		}
		return keys[i].code < keys[j].code
	})
	for _, k := range keys {
		g := groups[k]
		title := ""
		if r, ok := ruleByCode[k.code]; ok {
			title = r.Title
		}
		fmt.Fprintf(w, "\n── [%s] %s — %s (%d)\n", k.sev, k.code, title, len(g))
		shown := g
		if !full && len(g) > 8 {
			shown = g[:8]
		}
		hints := map[string]bool{}
		for _, x := range shown {
			subj := ""
			if x.Subject != "" {
				subj = x.Subject + ": "
			}
			fmt.Fprintf(w, "   • %-26s %s%s\n", shortPos(x.Pos), subj, x.Message)
			if x.Hint != "" && !hints[x.Hint] {
				fmt.Fprintf(w, "     ↳ %s\n", x.Hint)
				hints[x.Hint] = true
			}
		}
		if len(shown) < len(g) {
			fmt.Fprintf(w, "   … và %d trường hợp tương tự (thêm --full để xem hết)\n", len(g)-len(shown))
		}
	}
}

// Rule mô tả một luật.
type Rule struct {
	Code    string
	Title   string
	Default Severity
	Policy  string // khóa policy điều chỉnh được; rỗng = luật cứng
}

var rules = []Rule{
	{"SYN01", "Lỗi từ vựng (ký tự, số, chuỗi viết sai)", Error, ""},
	{"SYN02", "Lỗi cú pháp", Error, ""},
	{"SYN03", "Đơn vị hoặc đại lượng viết sai", Error, ""},
	{"SYN04", "Dòng hoặc thuộc tính không được phép ở đây", Error, ""},
	{"SYN05", "Thuộc tính khai báo hai lần", Error, ""},
	{"PKG01", "Gói (package/import) không hợp lệ", Error, ""},
	{"REF01", "Tên chưa được khai báo", Error, ""},
	{"REF02", "Tên bị khai báo trùng", Error, ""},
	{"REF03", "Tham chiếu vòng tròn", Error, ""},
	{"TYP01", "Sai kiểu (số / đúng-sai / chuỗi / tập việc)", Error, ""},
	{"TYP02", "Gọi hàm sai số đối số hoặc sai loại đối số", Error, ""},
	{"TYP03", "Cần một giá trị hằng (tính được khi kiểm tra)", Error, ""},
	{"CTX01", "Dùng sai ngữ cảnh", Error, ""},
	{"UNI01", "Phép tính trên hai đại lượng khác đơn vị", Error, ""},
	{"UNI02", "Đơn vị khai báo khác đơn vị suy ra từ công thức", Error, ""},
	{"UNI03", "Giá trị khác đơn vị với nơi dùng", Error, ""},
	{"UNI04", "Số trơn mơ hồ (cần ghi rõ % hoặc đơn vị)", Error, ""},
	{"THR01", "Số ngưỡng không khớp số mức của thang", Error, ""},
	{"THR02", "Thứ tự ngưỡng mâu thuẫn với chiều tích cực", Error, ""},
	{"THR03", "Mục tiêu khác ngưỡng vào mức 'đạt mục tiêu'", Error, ""},
	{"SCL01", "Thang mức điểm (scale) không hợp lệ", Error, ""},
	{"SCL02", "Bảng xếp loại (grading) không hợp lệ", Error, ""},
	{"SCL03", "Hàm chấm điểm ra ngoài thang hoặc không đơn điệu", Error, ""},
	{"WGT01", "Tổng trọng số các part của org ≠ 100%", Error, "weights_sum_100"},
	{"WGT02", "Tổng trọng số % các KPI trong part ≠ 100%", Error, "weights_sum_100"},
	{"WGT03", "Tổng trọng số các part của template ≠ 100%", Error, "weights_sum_100"},
	{"WGT04", "Tổng tỷ lệ các bên đánh giá (review) ≠ 100%", Error, ""},
	{"WGT05", "Trộn hai kiểu trọng số, hoặc điểm quan trọng ngoài 1–3", Error, ""},
	{"WGT06", "Quá nhiều KPI trong một part — trọng số bị pha loãng", Warning, "max_kpis_per_part"},
	{"PAR01", "Tham số truyền vào không tồn tại", Error, ""},
	{"PAR02", "Giá trị tham số ngoài khoảng cho phép", Error, ""},
	{"POL01", "Policy khai báo sai", Error, ""},
	{"REQ01", "Thiếu nguồn dữ liệu", Error, "require_source"},
	{"REQ02", "Thiếu tần suất đo", Error, "require_frequency"},
	{"REQ03", "KPI không có cách chấm điểm (không có mục tiêu đo được)", Error, "require_target"},
	{"REQ04", "Thiếu thuộc tính bắt buộc", Error, ""},
	{"REQ05", "Vai trò đánh giá không hợp lệ", Error, ""},
	{"FRQ01", "KPI đo dày hơn dữ liệu đầu vào", Warning, "frequency_consistency"},
	{"TPL01", "Hai template có thể cùng áp cho một người", Error, ""},
	{"QUA01", "Phần chấm tay (review) chiếm tỷ trọng vượt trần", Warning, "qualitative_max"},
	{"USE01", "Khai báo nhưng không được dùng", Warning, "unused"},
	{"DOC01", "KPI hoặc measure thiếu mô tả đo gì (what) hoặc văn bản căn cứ (basis)", Off, "require_basis"},
	{"DOC02", "Chữ mô tả ghi cứng giá trị của một tham số", Warning, ""},
	{"HOST01", "Bộ KPI dùng thứ mà chương trình nhúng không gửi", Error, ""},
	{"DAT01", "Số liệu không hợp lệ", Error, ""},
	{"DAT02", "Thiếu số liệu", Error, ""},
	{"DAT03", "Không tính được (chia cho 0, tập việc rỗng…)", Warning, ""},
	{"DAT04", "Thiếu minh chứng bắt buộc", Error, ""},
	{"DAT05", "Dữ liệu nhắc tới thứ không có trong bộ KPI", Warning, ""},
	{"DAT06", "Việc đã xong nhưng thiếu ngày xong", Warning, ""},
	{"DAT07", "Số liệu không có kỳ nên không tua được", Warning, ""},
	{"TPL02", "Người không khớp template nào, hoặc khớp nhiều template", Warning, ""},
	{"QTA01", "Vượt giới hạn tỷ lệ xếp loại (limit)", Warning, "quota"},
	{"CAP01", "Xếp loại bị giới hạn bởi kết quả của tổ chức", Info, ""},
}

var ruleByCode = func() map[string]Rule {
	m := map[string]Rule{}
	for _, r := range rules {
		m[r.Code] = r
	}
	return m
}()

// Rules trả danh sách luật.
func Rules() []Rule { return rules }
