package kpil

import (
	"fmt"
	"strings"
)

// TaskSet: một tập việc mà công thức dùng, vd tasks.where(isOwner && done) và mã các việc trong đó.
type TaskSet struct {
	Expr  string   `json:"expr" yaml:"expr"`
	Tasks []string `json:"tasks" yaml:"tasks"`
}

// Explanation: các tập việc mà công thức của một KPI dùng khi chấm một đối tượng.
type Explanation struct {
	KPI     string    `json:"kpi" yaml:"kpi"`
	Subject string    `json:"subject" yaml:"subject"`
	Sets    []TaskSet `json:"sets" yaml:"sets"`
	// Note: lý do công thức không tính được (thiếu số liệu, chia cho 0…), nếu có.
	Note string `json:"note,omitempty" yaml:"note,omitempty"`
}

// Explain trả các tập việc (theo thứ tự công thức dùng tới) mà KPI kpi dùng khi chấm subject
// ("org" hoặc id một người trong số liệu). kpi là tên KPI của gói, hoặc "bídanh.Tên" của gói
// chuẩn (vd "nd335.SoLuong"). Dùng đúng bộ tính của Score: cùng kỳ, cùng định nghĩa trường việc.
// Tập "tasks" là mọi việc của kỳ. KPI chấm tay (review) không có công thức nên không có tập nào.
func Explain(pkg *Package, data *Data, kpi, subjectID string) (*Explanation, error) {
	k := findKPI(pkg, kpi)
	if k == nil {
		return nil, fmt.Errorf("không có KPI '%s'", kpi)
	}
	s := &subject{id: subjectID, tasks: data.tasksInPeriod()}
	if subjectID != "org" {
		for _, p := range data.People {
			if p.ID == subjectID {
				s.person = p
			}
		}
		if s.person == nil {
			return nil, fmt.Errorf("không có người '%s' trong số liệu", subjectID)
		}
	}
	e := newEvaluator(pkg, data, &Diags{policy: pkg.Policy})
	sets := []TaskSet{}
	e.trace = &sets
	ex := &Explanation{KPI: kpi, Subject: subjectID}
	if k.Formula != nil {
		if _, err := e.kpiValue(k, s); err != nil {
			ex.Note = err.msg
		}
	}
	ex.Sets = sets
	return ex, nil
}

func findKPI(pkg *Package, name string) *KPI {
	p := pkg
	for i := 0; i < len(name); i++ {
		if name[i] == '.' {
			ip, ok := pkg.Imports[name[:i]]
			if !ok {
				return nil
			}
			p, name = ip, name[i+1:]
			break
		}
	}
	for _, k := range p.KPIs {
		if k.Name == name {
			return k
		}
	}
	return nil
}

// Text: dạng chữ của Explanation (lệnh kpil explain).
func (x *Explanation) Text() string {
	var b strings.Builder
	fmt.Fprintf(&b, "KPI %s — %s\n", x.KPI, x.Subject)
	if len(x.Sets) == 0 {
		b.WriteString("(công thức không dùng tập việc nào)\n")
	}
	for _, s := range x.Sets {
		fmt.Fprintf(&b, "• %s → %d việc", s.Expr, len(s.Tasks))
		if len(s.Tasks) > 0 {
			fmt.Fprintf(&b, ": %s", strings.Join(s.Tasks, ", "))
		}
		b.WriteString("\n")
	}
	if x.Note != "" {
		fmt.Fprintf(&b, "Không tính được: %s\n", x.Note)
	}
	return b.String()
}
