//go:build ignore

// Sinh rust/src/unicode_tables.rs từ bảng Unicode của Go, để bản Rust phân loại ký tự
// (chữ cái, chữ số, ký tự in được) giống hệt bản Go.
//
//	go run rust/tools/gen_unicode.go > rust/src/unicode_tables.rs
package main

import (
	"fmt"
	"unicode"
)

func ranges(f func(rune) bool) [][2]rune {
	var out [][2]rune
	start := rune(-1)
	for r := rune(0); r <= unicode.MaxRune+1; r++ {
		in := r <= unicode.MaxRune && f(r)
		if in && start < 0 {
			start = r
		}
		if !in && start >= 0 {
			out = append(out, [2]rune{start, r - 1})
			start = -1
		}
	}
	return out
}

func emit(name, doc string, rs [][2]rune) {
	fmt.Printf("/// %s\npub(crate) static %s: &[(u32, u32)] = &[\n", doc, name)
	for i, r := range rs {
		if i%6 == 0 {
			fmt.Print("    ")
		}
		fmt.Printf("(0x%X, 0x%X),", r[0], r[1])
		if i%6 == 5 || i == len(rs)-1 {
			fmt.Println()
		} else {
			fmt.Print(" ")
		}
	}
	fmt.Println("];")
	fmt.Println()
}

func main() {
	fmt.Printf("// Tệp sinh tự động bằng `go run rust/tools/gen_unicode.go` (Unicode %s) — đừng sửa tay.\n\n", unicode.Version)
	emit("LETTER", "unicode.IsLetter của Go (nhóm L).", ranges(unicode.IsLetter))
	emit("DIGIT", "unicode.IsDigit của Go (nhóm Nd).", ranges(unicode.IsDigit))
	emit("PRINT", "unicode.IsPrint của Go.", ranges(unicode.IsPrint))
}
