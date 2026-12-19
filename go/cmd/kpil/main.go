// Lệnh kpil — trình kiểm tra và chấm điểm cho ngôn ngữ KPIL.
//
//	kpil check <tệp.kpil>…                     kiểm tra bộ KPI
//	kpil score <tệp.kpil>… --data <số-liệu.yaml> [--person id|all]
//	kpil explain <tệp.kpil>… --data <số-liệu.yaml> --kpi <tên> [--person id]
//	                                           các việc mà công thức KPI tính (org nếu không có --person)
//	                                           (score, explain: --at yyyy-mm-dd tua số liệu về ngày đó, §19)
//	kpil ir    <tệp.kpil>… [--json]             xuất dạng trung gian (YAML mặc định)
//	kpil std   [tên]                            xem mã nguồn thư viện chuẩn
//	kpil rules                                  danh sách luật kiểm tra
//
// Cờ chung: --param ten=giá-trị (lặp lại được), --full, --json.
package main

import (
	"encoding/json"
	"fmt"
	"os"
	"strings"
	"time"

	"gopkg.in/yaml.v3"

	"kpil"
)

type flags struct {
	files  []string
	params map[string]string
	data   string
	person string
	kpi    string
	at     string
	json   bool
	full   bool
}

func usage() {
	fmt.Fprint(os.Stderr, `kpil — ngôn ngữ đặc tả và chấm điểm KPI

  kpil check <tệp.kpil>…  [--param ten=giá-trị]… [--full] [--json]
  kpil score <tệp.kpil>…  --data <số-liệu.yaml> [--at yyyy-mm-dd] [--person <id>|all] [--param …]… [--json]
  kpil explain <tệp.kpil>… --data <số-liệu.yaml> --kpi <tên> [--at yyyy-mm-dd] [--person <id>] [--param …]… [--json]
  kpil ir    <tệp.kpil>…  [--param …]… [--json]
  kpil std   [tên-gói]
  kpil rules
`)
	os.Exit(2)
}

func parseFlags(args []string) flags {
	f := flags{params: map[string]string{}}
	for i := 0; i < len(args); i++ {
		a := args[i]
		next := func() string {
			if i+1 >= len(args) {
				fmt.Fprintf(os.Stderr, "thiếu giá trị sau %s\n", a)
				os.Exit(2)
			}
			i++
			return args[i]
		}
		switch {
		case a == "--param" || a == "-p":
			kv := next()
			k, v, ok := strings.Cut(kv, "=")
			if !ok {
				fmt.Fprintf(os.Stderr, "--param cần dạng ten=giá-trị, vd --param orgShare=50%%\n")
				os.Exit(2)
			}
			f.params[strings.TrimSpace(k)] = strings.TrimSpace(v)
		case a == "--data":
			f.data = next()
		case a == "--person":
			f.person = next()
		case a == "--at":
			f.at = next()
		case a == "--kpi":
			f.kpi = next()
		case a == "--json":
			f.json = true
		case a == "--full":
			f.full = true
		case strings.HasPrefix(a, "-"):
			fmt.Fprintf(os.Stderr, "cờ lạ %s\n", a)
			usage()
		default:
			f.files = append(f.files, a)
		}
	}
	return f
}

func main() {
	if len(os.Args) < 2 {
		usage()
	}
	cmd := os.Args[1]
	f := parseFlags(os.Args[2:])
	switch cmd {
	case "rules":
		fmt.Printf("%-6s %-9s %-22s %s\n", "Mã", "Mặc định", "Khóa policy", "Luật")
		for _, r := range kpil.Rules() {
			p := r.Policy
			if p == "" {
				p = "(cứng)"
			}
			fmt.Printf("%-6s %-9s %-22s %s\n", r.Code, r.Default.Key(), p, r.Title)
		}
		return
	case "std":
		if len(f.files) == 0 {
			for _, n := range kpil.StdPackages() {
				fmt.Println("kpil/" + n)
			}
			return
		}
		src, ok := kpil.StdSource(strings.TrimPrefix(f.files[0], "kpil/"))
		if !ok {
			fmt.Fprintf(os.Stderr, "không có gói chuẩn %s\n", f.files[0])
			os.Exit(1)
		}
		os.Stdout.Write(src)
		return
	case "check", "score", "ir", "explain":
	default:
		usage()
	}
	if len(f.files) == 0 {
		usage()
	}
	var data *kpil.Data
	var cut []kpil.Diagnostic
	if cmd == "explain" && f.kpi == "" {
		fmt.Fprintln(os.Stderr, "explain cần --kpi <tên KPI>")
		os.Exit(2)
	}
	if cmd == "score" || cmd == "explain" {
		if f.data == "" {
			fmt.Fprintf(os.Stderr, "%s cần --data <tệp số liệu .yaml>\n", cmd)
			os.Exit(2)
		}
		var err error
		data, err = kpil.LoadData(f.data)
		if err != nil {
			fmt.Fprintln(os.Stderr, "✗", err)
			os.Exit(1)
		}
		if f.at != "" {
			day, err := time.Parse(time.DateOnly, f.at)
			if err != nil {
				fmt.Fprintf(os.Stderr, "--at cần ngày dạng yyyy-mm-dd, không phải '%s'\n", f.at)
				os.Exit(2)
			}
			if data, cut, err = data.At(day); err != nil {
				fmt.Fprintln(os.Stderr, "✗", err)
				os.Exit(1)
			}
		}
		// tham số trong tệp số liệu; --param trên dòng lệnh được ưu tiên hơn
		for k, v := range data.Params {
			if _, set := f.params[k]; !set {
				f.params[k] = v
			}
		}
	}
	pkg, d := kpil.CompileFiles(f.files, kpil.Options{Params: f.params})
	d.Sort()
	nErr := d.Count(kpil.Error)
	switch cmd {
	case "check":
		if f.json {
			out, _ := json.MarshalIndent(d.List, "", "  ")
			fmt.Println(string(out))
		} else {
			fmt.Printf("Gói %s: %d tham số · %d measure · %d kpi · %d template%s\n", pkg.Name, len(pkg.Params), len(pkg.Measures), len(pkg.KPIs), len(pkg.Templates), orgText(pkg))
			fmt.Printf("Kết quả: %d LỖI · %d CẢNH BÁO · %d GHI CHÚ\n", nErr, d.Count(kpil.Warning), d.Count(kpil.Info))
			d.Print(os.Stdout, f.full)
			if nErr > 0 {
				fmt.Printf("\n✗ KHÔNG HỢP LỆ (%d lỗi)\n", nErr)
			} else {
				fmt.Println("\n✓ HỢP LỆ")
			}
		}
		if nErr > 0 {
			os.Exit(1)
		}
		return
	}
	if nErr > 0 {
		fmt.Fprintf(os.Stderr, "✗ Bộ KPI còn %d lỗi — dừng (chạy 'kpil check' để xem chi tiết)\n", nErr)
		d.Print(os.Stderr, false)
		os.Exit(1)
	}
	if cmd == "ir" {
		ir := kpil.BuildIR(pkg)
		if f.json {
			out, _ := json.MarshalIndent(ir, "", "  ")
			fmt.Println(string(out))
		} else {
			out, _ := yaml.Marshal(ir)
			os.Stdout.Write(out)
		}
		return
	}
	if cmd == "explain" {
		subj := f.person
		if subj == "" {
			subj = "org"
		}
		ex, err := kpil.Explain(pkg, data, f.kpi, subj)
		if err != nil {
			fmt.Fprintln(os.Stderr, "✗", err)
			os.Exit(1)
		}
		if f.json {
			out, _ := json.MarshalIndent(ex, "", "  ")
			fmt.Println(string(out))
		} else {
			fmt.Print(ex.Text())
		}
		return
	}
	rep, dd := kpil.Score(pkg, data)
	dd.List = append(cut, dd.List...)
	dd.Sort()
	if f.json {
		out, _ := json.MarshalIndent(map[string]any{"report": rep, "issues": dd.List}, "", "  ")
		fmt.Println(string(out))
	} else {
		fmt.Print(rep.Text(f.person))
		if len(dd.List) > 0 {
			fmt.Printf("\nVẤN ĐỀ SỐ LIỆU: %d LỖI · %d CẢNH BÁO · %d GHI CHÚ\n", dd.Count(kpil.Error), dd.Count(kpil.Warning), dd.Count(kpil.Info))
			dd.Print(os.Stdout, f.full)
		}
	}
	if dd.Count(kpil.Error) > 0 {
		os.Exit(1)
	}
}

func orgText(p *kpil.Package) string {
	if p.Org != nil {
		return " · org " + p.Org.Name
	}
	return ""
}
