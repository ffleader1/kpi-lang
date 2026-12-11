package main

import (
	"encoding/json"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
	"testing"
)

var bin string

func TestMain(m *testing.M) {
	dir, err := os.MkdirTemp("", "kpil-cli")
	if err != nil {
		panic(err)
	}
	bin = filepath.Join(dir, "kpil")
	if runtime.GOOS == "windows" {
		bin += ".exe"
	}
	if out, err := exec.Command("go", "build", "-o", bin, ".").CombinedOutput(); err != nil {
		panic(string(out))
	}
	code := m.Run()
	os.RemoveAll(dir)
	os.Exit(code)
}

func run(t *testing.T, args ...string) (string, int) {
	t.Helper()
	cmd := exec.Command(bin, args...)
	cmd.Dir = "../../.."
	out, err := cmd.CombinedOutput()
	code := 0
	if ee, ok := err.(*exec.ExitError); ok {
		code = ee.ExitCode()
	} else if err != nil {
		t.Fatal(err)
	}
	return string(out), code
}

func TestCLI(t *testing.T) {
	acme, _ := filepath.Glob(filepath.Join("..", "..", "..", "examples", "acme", "*.kpil"))
	if len(acme) == 0 {
		t.Fatal("không thấy examples/acme/*.kpil")
	}
	var files []string
	for _, f := range acme {
		// lệnh chạy ở thư mục gốc repo: đường dẫn tương đối tính từ đó (đúng cả với dấu \ của Windows)
		files = append(files, filepath.Join("examples", "acme", filepath.Base(f)))
	}
	data := filepath.Join("examples", "acme", "data_2026.yaml")
	cases := []struct {
		name string
		args []string
		code int
		has  []string
	}{
		{"check ok", append([]string{"check"}, files...), 0, []string{"✓ HỢP LỆ", "3 template"}},
		{"check sai", []string{"check", "examples/errors/errors.kpil"}, 1, []string{"WGT01", "✗ KHÔNG HỢP LỆ"}},
		{"check json", []string{"check", "examples/errors/errors.kpil", "--json"}, 1, []string{`"code"`}},
		{"param", append(append([]string{"check"}, files...), "--param", "orgShare=120%"), 1, []string{"PAR02"}},
		{"param sai cú pháp", append(append([]string{"check"}, files...), "--param", "abc"), 2, []string{"ten=giá-trị"}},
		{"score", append(append([]string{"score"}, files...), "--data", data), 0, []string{"TỔ CHỨC", "CÁ NHÂN"}},
		{"score một người", append(append([]string{"score"}, files...), "--data", data, "--person", "lead-plt"), 0, []string{"Jordan Lee"}},
		{"score param", append(append([]string{"score"}, files...), "--data", data, "--param", "orgShare=50%"), 0, []string{"50% (truyền vào)"}},
		{"score json", append(append([]string{"score"}, files...), "--data", data, "--json"), 0, []string{`"people"`}},
		{"score thiếu data", append([]string{"score"}, files...), 2, nil},
		{"ir yaml", append([]string{"ir"}, files...), 0, []string{"kpil_ir:"}},
		{"ir json", append(append([]string{"ir"}, files...), "--json"), 0, []string{`"kpil_ir"`}},
		{"std", []string{"std"}, 0, []string{"kpil/nd335"}},
		{"std nd335", []string{"std", "nd335"}, 0, []string{"package nd335"}},
		{"rules", []string{"rules"}, 0, []string{"WGT01", "weights_sum_100"}},
		{"lệnh lạ", []string{"xyz"}, 2, nil},
		{"tệp không có", []string{"check", "khong-co.kpil"}, 1, []string{"PKG01"}},
	}
	for _, c := range cases {
		out, code := run(t, c.args...)
		if code != c.code {
			t.Errorf("%s: mã thoát %d, muốn %d\n%s", c.name, code, c.code, out)
		}
		for _, h := range c.has {
			if !strings.Contains(out, h) {
				t.Errorf("%s: đầu ra thiếu %q\n%s", c.name, h, firstLines(out, 15))
			}
		}
	}
	out, _ := run(t, append(append([]string{"ir"}, files...), "--json")...)
	var m map[string]any
	if err := json.Unmarshal([]byte(out), &m); err != nil {
		t.Errorf("ir --json không phải JSON hợp lệ: %v", err)
	}
}

func firstLines(s string, n int) string {
	l := strings.Split(s, "\n")
	if len(l) > n {
		l = l[:n]
	}
	return strings.Join(l, "\n")
}
