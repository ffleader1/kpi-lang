package kpil

import (
	"bytes"
	"fmt"
	"os"
	"regexp"
	"strconv"
	"time"

	"gopkg.in/yaml.v3"

	"kpil/syntax"
)

// ───────────────────────── tệp số liệu (YAML) ─────────────────────────

// Q là một đại lượng ghi trong YAML: số (12, 1.2e9) hoặc chuỗi ("30%", "8.5 minute", "1.2e9 VND").
type Q struct {
	Raw  string
	Line int
}

func (q *Q) UnmarshalYAML(n *yaml.Node) error {
	if n.Kind != yaml.ScalarNode {
		return fmt.Errorf("dòng %d: cần một con số", n.Line)
	}
	q.Raw, q.Line = n.Value, n.Line
	return nil
}

// MValue: giá trị một measure nhập tay trong kỳ.
type MValue struct {
	Actual   *Q             `yaml:"actual"`
	Plan     *Q             `yaml:"plan"`
	Prev     *Q             `yaml:"prev"`
	Evidence string         `yaml:"evidence"` // đường dẫn/URL minh chứng (vd gs://bucket/…)
	Periods  []*PeriodValue `yaml:"periods"`  // (tùy chọn) số từng kỳ con, cũ → mới; measure gộp theo agg
	Line     int            `yaml:"-"`
}

// PeriodValue: số của một kỳ con (vd một tháng) của measure nhập tay.
type PeriodValue struct {
	Period   string `yaml:"period"` // nhãn kỳ, vd "2027-03", "2027-Q1"
	Actual   *Q     `yaml:"actual"`
	Plan     *Q     `yaml:"plan"`
	Evidence string `yaml:"evidence"`
	Line     int    `yaml:"-"`
}

func (p *PeriodValue) UnmarshalYAML(n *yaml.Node) error {
	type raw PeriodValue
	var r raw
	if err := n.Decode(&r); err != nil {
		return err
	}
	*p = PeriodValue(r)
	p.Line = n.Line
	return nil
}

func (m *MValue) UnmarshalYAML(n *yaml.Node) error {
	m.Line = n.Line
	if n.Kind == yaml.ScalarNode {
		m.Actual = &Q{n.Value, n.Line}
		return nil
	}
	type raw MValue
	var r raw
	if err := n.Decode(&r); err != nil {
		return err
	}
	*m = MValue(r)
	m.Line = n.Line
	return nil
}

// Date: yyyy-mm-dd.
type Date struct{ time.Time }

func (d *Date) UnmarshalYAML(n *yaml.Node) error {
	t, err := time.Parse("2006-01-02", n.Value)
	if err != nil {
		return fmt.Errorf("dòng %d: ngày %q phải có dạng yyyy-mm-dd", n.Line, n.Value)
	}
	d.Time = t
	return nil
}

type Period struct {
	From Date `yaml:"from"`
	To   Date `yaml:"to"`
}

// Person: một người trong tổ chức (chương trình nhúng cung cấp).
type Person struct {
	ID      string `yaml:"id" json:"id"`
	Name    string `yaml:"name" json:"name"`
	Title   string `yaml:"title" json:"title"`
	Unit    string `yaml:"unit" json:"unit"`
	Scope   string `yaml:"scope" json:"scope"` // phạm vi quản lý: none | unit | pct | all
	Manager string `yaml:"manager" json:"manager,omitempty"`
	// v4 (§17.4): loại đối tượng (vd can_bo, co_so_gd) và thuộc tính tự do (vd khoi: P1), cho điều kiện for
	Kind  string            `yaml:"kind" json:"kind,omitempty"`
	Attrs map[string]string `yaml:"attrs" json:"attrs,omitempty"`
}

// Task: một việc (từ hệ thống theo dõi công việc).
type Task struct {
	Code   string   `yaml:"code"`
	Name   string   `yaml:"name"`
	Type   string   `yaml:"type"`  // chien_luoc | trong_tam | thuong_xuyen | phat_sinh
	Group  string   `yaml:"group"` // A | B | C | D
	Tags   []string `yaml:"tags"`  // Nghị quyết / NV quan trọng
	Unit   string   `yaml:"unit"`
	Owner  string   `yaml:"owner"`  // người thực hiện chính
	People []string `yaml:"people"` // người thực hiện, phối hợp
	PCT    string   `yaml:"pct"`    // lãnh đạo phụ trách (dùng cho scope: pct)
	Status string   `yaml:"status"` // new | doing | done | paused | cancelled
	Due    *Date    `yaml:"due"`
	Done   *Date    `yaml:"done"`
	Errors float64  `yaml:"errors"` // số lỗi lớn của sản phẩm
	Delays float64  `yaml:"delays"` // số lần chậm không có lý do khách quan
	Weight *float64 `yaml:"weight"` // hệ số quy đổi sản phẩm chuẩn (mặc định 1)
	Key    bool     `yaml:"key"`    // trọng điểm
	Proof  bool     `yaml:"proof"`  // có minh chứng sản phẩm
	// v6 (§19): ngày tạo việc, chỉ dùng khi tua số liệu
	Created *Date `yaml:"created"`
}

// Data là toàn bộ số liệu của một kỳ đánh giá.
type Data struct {
	Version        int                                `yaml:"kpil_data"`
	TasksChosen    bool                               `yaml:"tasks_chosen"` // v5: chương trình nhúng đã chọn việc của kỳ, không lọc lại (§11.3)
	Period         Period                             `yaml:"period"`
	AsOf           *Date                              `yaml:"as_of"`
	Params         map[string]string                  `yaml:"params"`
	People         []*Person                          `yaml:"people"`
	Tasks          []*Task                            `yaml:"tasks"`
	Measures       map[string]*MValue                 `yaml:"measures"`
	PersonMeasures map[string]map[string]*MValue      `yaml:"person_measures"`
	Reviews        map[string]map[string]map[string]Q `yaml:"reviews"`
	Targets        map[string]map[string]Q            `yaml:"targets"`
	Feeds          map[string]*MValue                 `yaml:"feeds"` // v4: nguồn số liệu tự động (from = feed("…"))
	UnitNames      map[string]string                  `yaml:"unit_names"` // v6: mã phòng → tên đọc, chỉ để hiển thị (§19.3)
	File           string                             `yaml:"-"`
}

// LoadData đọc tệp số liệu YAML (khóa lạ là lỗi, để bắt lỗi gõ sai).
func LoadData(path string) (*Data, error) {
	b, err := os.ReadFile(path)
	if err != nil {
		return nil, err
	}
	return ParseData(path, b)
}

func ParseData(path string, b []byte) (*Data, error) {
	dec := yaml.NewDecoder(bytes.NewReader(b))
	dec.KnownFields(true)
	d := &Data{File: path}
	if err := dec.Decode(d); err != nil {
		return nil, fmt.Errorf("%s: %v", path, err)
	}
	if d.Period.From.IsZero() || d.Period.To.IsZero() {
		return nil, fmt.Errorf("%s: thiếu period: {from: yyyy-mm-dd, to: yyyy-mm-dd}", path)
	}
	if d.AsOf == nil {
		d.AsOf = &d.Period.To
	}
	return d, nil
}

func (d *Data) pos(line int) syntax.Pos { return syntax.Pos{File: d.File, Line: line, Col: 1} }

// tasksInPeriod: việc thuộc kỳ — hạn trong kỳ, hoặc xong trong kỳ, hoặc còn mở mà đã quá hạn từ trước.
func (d *Data) tasksInPeriod() []*Task {
	if d.TasksChosen {
		return d.Tasks
	}
	from, to := d.Period.From.Time, d.Period.To.Time
	in := func(t *Date) bool { return t != nil && !t.Before(from) && !t.After(to) }
	var out []*Task
	for _, t := range d.Tasks {
		open := t.Status != "done" && t.Status != "cancelled"
		if in(t.Due) || in(t.Done) || (open && t.Due != nil && t.Due.Before(from)) {
			out = append(out, t)
		}
	}
	return out
}

var reQty = regexp.MustCompile(`^\s*([+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?)\s*(%|.*?)\s*$`)

// quantity đọc "30%", "48 hour", "1.2e9 VND", "8.5", "80000 VND/employee" theo đơn vị mong đợi.
// Số trơn được hiểu theo đơn vị mong đợi, trừ khi đơn vị mong đợi là % (mơ hồ).
func (u *UnitTable) quantity(raw string, want Unit) (float64, string) {
	m := reQty.FindStringSubmatch(raw)
	if m == nil {
		return 0, fmt.Sprintf("%q không phải một con số (vd 30%%, 48 hour, 1.2e9 VND)", raw)
	}
	v, err := strconv.ParseFloat(m[1], 64)
	if err != nil {
		return 0, fmt.Sprintf("%q không phải số hợp lệ", m[1])
	}
	if m[2] == "" {
		if want.Dim.Dimensionless() && want.Scale != 1 {
			return 0, fmt.Sprintf("số trơn %q mơ hồ với đơn vị %s — ghi rõ, vd \"%s%%\"", raw, want, m[1])
		}
		return v * want.Scale, ""
	}
	var unit Unit
	if m[2] == "%" {
		unit = builtinUnits["pct"]
	} else {
		ue, errs := syntax.ParseExpr("", "1 ("+m[2]+")")
		n, ok := ue.(*syntax.NumberLit)
		if len(errs) > 0 || !ok || n.Unit == nil {
			return 0, fmt.Sprintf("đơn vị %q viết sai", m[2])
		}
		uu, err := u.FromExpr(n.Unit)
		if err != nil {
			return 0, err.Error()
		}
		unit = uu
	}
	if !unit.Dim.Equal(want.Dim) {
		return 0, fmt.Sprintf("%q có đơn vị %s, cần %s", raw, displayDim(unit), displayDim(want))
	}
	return v * unit.Scale, ""
}
