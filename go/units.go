package kpil

import (
	"fmt"
	"kpil/syntax"
	"math"
	"sort"
	"strconv"
	"strings"
	"unicode"
)

// Dim là vector thứ nguyên: tên thứ nguyên gốc → số mũ.
type Dim map[string]int

func (d Dim) clone() Dim {
	o := Dim{}
	for k, v := range d {
		if v != 0 {
			o[k] = v
		}
	}
	return o
}

func (d Dim) mul(e Dim, sign int) Dim {
	o := d.clone()
	for k, v := range e {
		o[k] += sign * v
		if o[k] == 0 {
			delete(o, k)
		}
	}
	return o
}

func (d Dim) Equal(e Dim) bool {
	a, b := d.clone(), e.clone()
	if len(a) != len(b) {
		return false
	}
	for k, v := range a {
		if b[k] != v {
			return false
		}
	}
	return true
}

func (d Dim) Dimensionless() bool { return len(d.clone()) == 0 }

// String hiển thị thứ nguyên dạng "VND/round" hoặc "1" nếu không thứ nguyên.
func (d Dim) String() string {
	var num, den []string
	keys := make([]string, 0, len(d))
	for k := range d {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	for _, k := range keys {
		v := d[k]
		name := dimDisplay(k)
		switch {
		case v == 1:
			num = append(num, name)
		case v > 1:
			num = append(num, fmt.Sprintf("%s^%d", name, v))
		case v == -1:
			den = append(den, name)
		case v < -1:
			den = append(den, fmt.Sprintf("%s^%d", name, -v))
		}
	}
	s := strings.Join(num, "*")
	if s == "" {
		s = "1"
	}
	if len(den) > 0 {
		s += "/" + strings.Join(den, "/")
	}
	return s
}

func dimDisplay(k string) string {
	switch k {
	case "time":
		return "thời gian"
	case "length":
		return "độ dài"
	case "mass":
		return "khối lượng"
	case "energy":
		return "năng lượng"
	}
	return k
}

// Unit là một đơn vị cụ thể: thứ nguyên + hệ số quy về đơn vị gốc.
type Unit struct {
	Dim   Dim
	Scale float64
	Name  string
}

func (u Unit) String() string {
	if u.Name != "" {
		return u.Name
	}
	return u.Dim.String()
}

var builtinUnits = map[string]Unit{
	"1":      {Dim{}, 1, "1"},
	"x":      {Dim{}, 1, "x"},
	"pct":    {Dim{}, 0.01, "%"},
	"%":      {Dim{}, 0.01, "%"},
	"bp":     {Dim{}, 0.0001, "bp"},
	"second": {Dim{"time": 1}, 1, "second"},
	"s":      {Dim{"time": 1}, 1, "second"},
	"minute": {Dim{"time": 1}, 60, "minute"},
	"min":    {Dim{"time": 1}, 60, "minute"},
	"hour":   {Dim{"time": 1}, 3600, "hour"},
	"h":      {Dim{"time": 1}, 3600, "hour"},
	"day":    {Dim{"time": 1}, 86400, "day"},
	"week":   {Dim{"time": 1}, 604800, "week"},
	"m":      {Dim{"length": 1}, 1, "m"},
	"km":     {Dim{"length": 1}, 1000, "km"},
	"mile":   {Dim{"length": 1}, 1609.344, "mile"},
	"m2":     {Dim{"length": 2}, 1, "m2"},
	"ha":     {Dim{"length": 2}, 10000, "ha"},
	"m3":     {Dim{"length": 3}, 1, "m3"},
	"l":      {Dim{"length": 3}, 0.001, "l"},
	"g":      {Dim{"mass": 1}, 0.001, "g"},
	"kg":     {Dim{"mass": 1}, 1, "kg"},
	"t":      {Dim{"mass": 1}, 1000, "t"},
	"kWh":    {Dim{"energy": 1}, 1, "kWh"},
	"MWh":    {Dim{"energy": 1}, 1000, "MWh"},
	"VND":    {Dim{"VND": 1}, 1, "VND"},
	"USD":    {Dim{"USD": 1}, 1, "USD"},
	"EUR":    {Dim{"EUR": 1}, 1, "EUR"},
	"point":  {Dim{"point": 1}, 1, "point"},
	"task":   {Dim{"task": 1}, 1, "task"},
}

// UnitTable gồm đơn vị có sẵn + đơn vị tự khai báo.
type UnitTable struct {
	custom map[string]Unit
}

func NewUnitTable() *UnitTable { return &UnitTable{custom: map[string]Unit{}} }

// Alias khai báo một đơn vị là bội số của đơn vị khác (unit trieuDong = 1000000 VND).
func (t *UnitTable) Alias(id string, u Unit) { t.custom[id] = u }

// Custom trả các đơn vị tự khai báo (tên → đơn vị).
func (t *UnitTable) Custom() map[string]Unit { return t.custom }

// FromExpr dựng đơn vị từ cây cú pháp đơn vị.
func (t *UnitTable) FromExpr(e *syntax.UnitExpr) (Unit, error) {
	res := Unit{Dim{}, 1, e.String()}
	for _, term := range e.Terms {
		u, ok := t.atom(term.Name)
		if term.Name == "1" {
			u, ok = builtinUnits["1"], true
		}
		if !ok {
			return Unit{}, fmt.Errorf("đơn vị '%s' chưa được khai báo%s (thêm 'unit %s' nếu là đơn vị đếm mới)", term.Name, suggest(term.Name, t.names()), term.Name)
		}
		n := term.Pow
		sign := 1
		if n < 0 {
			sign, n = -1, -n
		}
		for i := 0; i < n; i++ {
			res.Dim = res.Dim.mul(u.Dim, sign)
			if sign > 0 {
				res.Scale *= u.Scale
			} else {
				res.Scale /= u.Scale
			}
		}
	}
	if len(e.Terms) == 1 && e.Terms[0].Pow == 1 {
		if u, ok := t.atom(e.Terms[0].Name); ok {
			res.Name = u.Name
		}
	}
	return res, nil
}

func (t *UnitTable) names() []string {
	var out []string
	for k := range builtinUnits {
		out = append(out, k)
	}
	for k := range t.custom {
		out = append(out, k)
	}
	return out
}

func (t *UnitTable) Declare(id string) {
	t.custom[id] = Unit{Dim{id: 1}, 1, id}
}

func (t *UnitTable) atom(name string) (Unit, bool) {
	if u, ok := t.custom[name]; ok {
		return u, true
	}
	u, ok := builtinUnits[name]
	return u, ok
}

// Parse đọc biểu thức đơn vị: "VND/round", "round/employee/day", "m3/ha", "kWh*h".
func (t *UnitTable) Parse(expr string) (Unit, error) {
	s := strings.TrimSpace(expr)
	if s == "" {
		return Unit{}, fmt.Errorf("đơn vị trống")
	}
	if strings.Contains(strings.ToLower(s), " or ") || strings.Contains(strings.ToLower(s), "hoặc") {
		return Unit{}, fmt.Errorf("đơn vị %q có 'hoặc' — mỗi đại lượng chỉ được có MỘT đơn vị", s)
	}
	res := Unit{Dim{}, 1, s}
	sign := 1
	cur := strings.Builder{}
	flush := func() error {
		a := strings.TrimSpace(cur.String())
		cur.Reset()
		if a == "" {
			return fmt.Errorf("đơn vị %q bị thiếu thành phần", s)
		}
		pow := 1
		if i := strings.Index(a, "^"); i > 0 {
			p, err := strconv.Atoi(a[i+1:])
			if err != nil {
				return fmt.Errorf("số mũ sai trong %q", a)
			}
			pow, a = p, a[:i]
		}
		u, ok := t.atom(a)
		if !ok {
			return fmt.Errorf("đơn vị %q chưa được khai báo (thêm vào mục units:)", a)
		}
		for i := 0; i < pow; i++ {
			res.Dim = res.Dim.mul(u.Dim, sign)
			if sign > 0 {
				res.Scale *= u.Scale
			} else {
				res.Scale /= u.Scale
			}
		}
		return nil
	}
	for _, r := range s {
		if r == '/' || r == '*' {
			if err := flush(); err != nil {
				return Unit{}, err
			}
			if r == '/' {
				sign = -1
			} else {
				sign = 1
			}
			continue
		}
		cur.WriteRune(r)
	}
	if err := flush(); err != nil {
		return Unit{}, err
	}
	if bu, ok := builtinUnits[s]; ok {
		res.Name = bu.Name
	}
	return res, nil
}

func displayDim(u Unit) string {
	if u.Dim.Dimensionless() {
		return "không thứ nguyên (%, x)"
	}
	return u.Dim.String()
}

func isIdentStart(r rune) bool { return unicode.IsLetter(r) || r == '_' }
func isIdentPart(r rune) bool  { return unicode.IsLetter(r) || unicode.IsDigit(r) || r == '_' }

// fmtNum in số gọn theo kiểu Việt Nam.
func fmtNum(v float64, nd int) string {
	if math.IsNaN(v) {
		return "—"
	}
	if math.Abs(v-math.Round(v)) < 1e-9 && math.Abs(v) < 1e15 {
		return groupThousands(strconv.FormatInt(int64(math.Round(v)), 10))
	}
	s := strconv.FormatFloat(v, 'f', nd, 64)
	s = strings.TrimRight(strings.TrimRight(s, "0"), ".")
	parts := strings.SplitN(s, ".", 2)
	out := groupThousands(parts[0])
	if len(parts) == 2 {
		out += "," + parts[1]
	}
	return out
}

func groupThousands(s string) string {
	neg := strings.HasPrefix(s, "-")
	if neg {
		s = s[1:]
	}
	var b strings.Builder
	for i, r := range s {
		if i > 0 && (len(s)-i)%3 == 0 {
			b.WriteByte('.')
		}
		b.WriteRune(r)
	}
	if neg {
		return "-" + b.String()
	}
	return b.String()
}
