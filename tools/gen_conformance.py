#!/usr/bin/env python3
"""Sinh bộ kiểm thử tuân thủ (conformance) của KPIL vào tests/conformance/.

Mỗi ca là một thư mục NNN-ten/ gồm:
  input.kpil      (hoặc nhiều tệp *.kpil: một gói, có thể kèm gói được import)
  data.yaml       (tuỳ chọn) số liệu một kỳ để chấm điểm
  expect.yaml     kết quả mong đợi — xem tests/conformance/README.md

Bộ này độc lập ngôn ngữ: bản cài đặt bằng Rust (hay ngôn ngữ khác) chạy cùng các thư mục này.
Chạy:  python3 tools/gen_conformance.py   (xoá và sinh lại toàn bộ tests/conformance/[0-9]*)
"""
import os, shutil, yaml, textwrap, glob

ROOT = os.path.join(os.path.dirname(__file__), "..", "tests", "conformance")

G = '''grading G {
	"Tốt" >= 80%
	"Đạt" >= 50%
	"Kém" < 50%
}'''
S = '''scale S {
	level "Kém" 0%..60%
	level "Đạt" 70%..100% target
	level "Giỏi" 110%..120%
	step = 10%
}'''
K = '''kpi K "Tỷ lệ xong" {
	formula = tasks.where(done).count() / tasks.count()
	score = value
}'''
ORG = '''org O {
	grading = G
	part p 100% {
		use K
	}
}'''
BASE = G + "\n" + K + "\n" + ORG

cases = []
def case(name, src, diags=(), desc="", data=None, data_diags=None, scores=None, grades=None,
         items=None, parts=None, params=None, files=None, raw=False, data_refs=None, host=None, what_has=None, at=None):
    cases.append(dict(name=name, src=src, diags=list(diags), desc=desc, data=data, data_diags=data_diags,
                      scores=scores, grades=grades, items=items, parts=parts, params=params, files=files, raw=raw,
                      data_refs=data_refs, host=host, what_has=what_has, at=at))

def P(body):
    """Thêm dòng package ở đầu; dòng 2 của tệp là dòng đầu của body."""
    return "package t\n" + textwrap.dedent(body).strip("\n") + "\n"

# ═══════════════════════════ 1. Cú pháp (SYN) ═══════════════════════════
case("syn-minimal-valid", P(BASE), desc="Chương trình nhỏ nhất hợp lệ")
case("syn-missing-package", "kpi K {}\n", ["error SYN02@1:1"], raw=True, desc="Thiếu dòng package")
case("syn-number-unit-no-space", P("param a = 5km\n" + BASE), ["error SYN01@2:12"], desc="5km phải viết 5 km")
case("syn-single-ampersand", P(G + "\n" + ORG + '''
kpi K {
	formula = tasks.where(done & onTime).count() / tasks.count()
	score = value
}
'''), ["error SYN01@14:29"], desc="'&' đơn lẻ: báo lỗi rồi đọc tiếp như '&&'")
case("syn-curly-quotes", P('kpi K “T” {\n\tformula = tasks.where(done).count() / tasks.count()\n\tscore = value\n}\n' + G + "\n" + ORG), ["error SYN01@2:7"], desc="Dấu nháy cong: báo một lỗi rồi đọc tiếp như chuỗi")
case("syn-unclosed-string", P('kpi K "T {\n}\n'), ["error SYN01@2:7", "error SYN02@2:11", "error SYN02@3:1"], desc="Chuỗi không đóng; parser dừng an toàn")
case("syn-bad-escape", P('kpi K "a\\qb" {\n formula = 1\n score = value\n}\n' + G + "\n" + ORG), ["error SYN01@2:9"])
case("syn-chained-comparison", P('''
kpi K {
	formula = 1
	score = min(value, 1)
}
template T for 1 < 2 < 3 {
	grading = G
	part p 100% { use K }
}
''' + G), ["error SYN02@6:22"])
case("syn-map-equals", P('''
kpi R {
	review = {self = 30%, manager = 70%}
}
''' + G), ["error SYN02@3:17", "error SYN02@3:32"], desc="Trong { } dùng ':' không dùng '=' (mỗi chỗ một lỗi)")
case("syn-setting-colon", P('''
kpi K {
	formula: 1
}
'''), ["error SYN02@3:9"], desc="Thuộc tính dùng '=' không dùng ':'")
case("syn-unclosed-block", P('''
kpi K {
	formula = 1
'''), ["error SYN02@2:7"])
case("syn-part-toplevel", P('part p 100% {\n}\n'), ["error SYN02@2:1"], desc="part chỉ ở trong org/template")
case("syn-import-after-decl", P('param a = 1\nimport "kpil/nd335"\n'), ["error SYN02@3:1"])
case("syn-multiline-list-trailing-comma", P('''
kpi K {
	formula = tasks.where(done).count() / tasks.count()
	direction = up
	scale = S
	levels = [
		50%,
		90%,
	]
}
''' + S + "\n" + G + "\n" + ORG), [])
case("syn-missing-comma-multiline", P('''
kpi K {
	formula = tasks.where(done).count() / tasks.count()
	direction = up
	scale = S
	levels = [
		50%
		90%,
	]
}
''' + S + "\n" + G + "\n" + ORG), ["error SYN02@7:6"], desc="Thiếu dấu phẩy khi xuống dòng: một lỗi, chỉ đúng chỗ cần thêm ','")
case("syn-unknown-setting", P('''
kpi K {
	formula = tasks.where(done).count() / tasks.count()
	score = value
	mucTieu = 90%
}
''' + G + "\n" + ORG), ["error SYN04@5:2"])
case("syn-duplicate-setting", P('''
kpi K {
	formula = tasks.where(done).count() / tasks.count()
	score = value
	score = min(value, 1)
}
''' + G + "\n" + ORG), ["error SYN05@5:2"])
case("syn-soft-keyword-as-name", P('''
kpi K {
	formula = tasks.where(unit == "A").count() / tasks.count()
	unit = 1
	score = value
}
''' + G + "\n" + ORG), [], desc="unit/scale/grading… vẫn là tên thuộc tính và tên trường")
case("syn-comments", P('''
// chú thích dòng
/* chú thích
   nhiều dòng */
''' + BASE), [])
case("syn-weight-outside-part", P('''
kpi K "T" weight 2 {
	formula = tasks.where(done).count() / tasks.count()
	score = value
}
''' + G + "\n" + ORG), ["error SYN04@2:18"])

# ═══════════════════════════ 2. Gói (PKG) ═══════════════════════════
case("pkg-import-nd335", P('import "kpil/nd335"\n' + '''
org O {
	grading = nd335.XepLoai
	part p 100% {
		use nd335.SoLuong
	}
}
'''), ["error CTX01@7:3"], desc="KPI của từng người (isOwner) không dùng trong org")
case("pkg-unknown-import", P('import "kpil/khongco"\n' + BASE), ["error PKG01@2:1"])
case("pkg-non-kpil-import", P('import "github.com/x/y"\n' + BASE), ["error PKG01@2:1"])
case("pkg-two-files-same-package", None, [], files={
    "a.kpil": "package t\n" + G + "\n" + K + "\n",
    "b.kpil": "package t\n" + ORG + "\n"}, desc="Nhiều tệp cùng package ghép thành một gói")
case("pkg-two-files-different-package", None, ["error PKG01@1:9"], files={
    "a.kpil": "package t\n" + G + "\n" + K + "\n" + ORG + "\n",
    "b.kpil": "package u\n"})
case("pkg-unknown-member", P('import "kpil/nd335"\n' + '''
org O {
	grading = nd335.XepLoaii
	part p 100% { review = {self: 30%, superior: 70%} }
}
'''), ["error REF01@5:12", "warning QUA01@4:1"])

# ═══════════════════════════ 3. Tên (REF) ═══════════════════════════
case("ref-undeclared", P('''
kpi K {
	formula = tasks.where(done).count() / tasks.cout()
	score = value
}
''' + G + "\n" + ORG), ["error REF01@3:46"], desc="Gõ sai tên phương thức, có gợi ý")
case("ref-undeclared-measure", P('''
kpi K {
	formula = doanhThu / 2
	score = value
}
''' + G + "\n" + ORG), ["error REF01@3:12"])
case("ref-duplicate", P(K + "\n" + K + "\n" + G + "\n" + ORG), ["error REF02@6:5"])
case("ref-reserved", P('param tasks = 1\n' + BASE), ["error REF02@2:7"])
case("ref-cycle", P('''
measure a task { from = b }
measure b task { from = a }
kpi K {
	formula = a / tasks.count()
	score = value
}
''' + G + "\n" + ORG), ["error REF03@3:25"])
case("ref-limit-unknown-grade", P('''
grading G {
	"Tốt" >= 80%
	"Đạt" >= 50%
	"Kém" < 50%
	limit "Xuất sắc" <= 20% of "Tốt"
}
''' + K + "\n" + ORG), ["error REF01@6:8"])
case("ref-builtin-unit-redeclared", P('unit hour\n' + BASE), ["error REF02@2:6"])

# ═══════════════════════════ 4. Kiểu (TYP) ═══════════════════════════
case("typ-formula-bool", P('''
kpi K {
	formula = tasks.count() > 3 task
	score = 1
}
''' + G + "\n" + ORG), ["error TYP01@3:12"])
case("typ-not-on-number", P('''
kpi K {
	formula = tasks.where(!errors).count() / tasks.count()
	score = value
}
''' + G + "\n" + ORG), ["error TYP01@3:24"])
case("typ-where-needs-bool", P('''
kpi K {
	formula = tasks.where(errors).count() / tasks.count()
	score = value
}
''' + G + "\n" + ORG), ["error TYP01@3:24"])
case("typ-func-arity", P('''
kpi K {
	formula = abs(1, 2)
	score = value
}
''' + G + "\n" + ORG), ["error TYP02@3:15"])
case("typ-method-without-call", P('''
kpi K {
	formula = tasks.count / 2
	score = value
}
''' + G + "\n" + ORG), ["error TYP02@3:18"])
case("typ-score-has-unit", P('''
kpi K {
	formula = tasks.count()
	score = value
}
''' + G + "\n" + ORG), ["error TYP01@4:10"], desc="score phải là tỷ lệ không đơn vị")
case("typ-score-ignores-value", P('''
kpi K {
	formula = tasks.where(done).count() / tasks.count()
	score = 100%
}
''' + G + "\n" + ORG), ["error TYP01@4:10"])
case("typ-selector-not-bool", P('''
template T for title {
	grading = G
	part p 100% { review = {self: 30%, manager: 70%} }
}
''' + G), ["error TYP01@2:16", "warning QUA01@2:1"])
case("typ-param-not-const", P('''
param a = tasks.count()
''' + BASE), ["error TYP03@2:11", "warning USE01@2"])

# ═══════════════════════════ 5. Ngữ cảnh (CTX) ═══════════════════════════
case("ctx-task-field-outside-where", P('''
kpi K {
	formula = errors
	score = value
}
''' + G + "\n" + ORG), ["error CTX01@3:12"])
case("ctx-input-in-formula", P('''
kpi K {
	formula = input
	score = value
}
''' + G + "\n" + ORG), ["error CTX01@3:12"])
case("ctx-person-kpi-in-org", P('''
kpi K {
	formula = tasks.where(isOwner && done).count() / tasks.where(isOwner).count()
	score = value
}
''' + G + "\n" + ORG), ["error CTX01@14:3"])
case("ctx-person-kpi-in-template", P('''
kpi K {
	formula = tasks.where(isOwner && done).count() / tasks.where(isOwner).count()
	score = value
}
template T for title == "CV" {
	grading = G
	part p 100% { use K }
}
''' + G), [])
case("ctx-manager-in-org", P(G + "\n" + '''
org O {
	grading = G
	part p 100% { review = {self: 30%, manager: 70%} }
}
'''), ["error REQ05@10:25", "warning QUA01@8:1"])

# ═══════════════════════════ 6. Đơn vị (UNI) ═══════════════════════════
case("uni-add-different-units", P('''
measure tien VND { from = input
	source = "x"
	every = month }
measure gio hour { from = input
	source = "x"
	every = month }
kpi K {
	formula = tien + gio
	score = value
}
''' + G + "\n" + ORG), ["error UNI01@9:17"])
case("uni-declared-vs-inferred", P('''
measure tien VND { from = input
	source = "x"
	every = month }
kpi K {
	formula = tien / tasks.count()
	unit = VND/hour
	direction = up
	scale = S
	levels = [1 (VND/hour), 2 (VND/hour)]
}
''' + S + "\n" + G + "\n" + ORG), ["error UNI02@7:9"])
case("uni-threshold-unit-mismatch", P('''
measure t hour { from = input
	source = "x"
	every = month }
kpi K {
	formula = t
	direction = down
	scale = S
	levels = [24 hour, 2 day]
}
''' + S + "\n" + G + "\n" + ORG), ["error THR02@9:11"], desc="2 day = 48 hour > 24 hour: chiều down thì ngưỡng phải giảm dần")
case("uni-threshold-wrong-dimension", P('''
measure t hour { from = input
	source = "x"
	every = month }
kpi K {
	formula = t
	direction = down
	scale = S
	levels = [48 hour, 5 VND]
}
''' + S + "\n" + G + "\n" + ORG), ["error UNI03@9:21"])
case("uni-bare-number-ambiguous", P('''
kpi K {
	formula = tasks.where(done).count() / tasks.count()
	direction = up
	scale = S
	levels = [50, 80]
}
''' + S + "\n" + G + "\n" + ORG), ["error UNI04@6:12", "error UNI04@6:16"], desc="KPI là tỷ lệ: ghi 50% chứ không ghi 50")
case("uni-bare-number-takes-unit", P('''
measure t hour { from = input
	source = "x"
	every = month }
kpi K {
	formula = t
	unit = hour
	direction = down
	scale = S
	levels = [48, 24]
}
''' + S + "\n" + G + "\n" + ORG), [], desc="Số trơn nhận đơn vị của KPI khi đơn vị không phải %")
case("uni-alias-scale", P('''
unit trieuDong = 1000000 VND
measure tien VND { from = input
	source = "x"
	every = month }
kpi K {
	formula = tien
	unit = trieuDong
	direction = up
	scale = S
	levels = [100 trieuDong, 3e8 VND]
}
''' + S + "\n" + G + "\n" + ORG), [], desc="Bí danh đơn vị có hệ số")
case("uni-custom-unit", P('''
unit vong
measure soVong vong { from = input
	source = "x"
	every = month }
measure soNguoi employee { from = input
	source = "x"
	every = month }
kpi K {
	formula = soVong / soNguoi
	unit = vong/employee
	direction = up
	scale = S
	levels = [1 (vong/employee), 2 (vong/employee)]
}
''' + S + "\n" + G + "\n" + ORG), ["error SYN03@6:17", "error SYN03@11:9"], desc="employee chưa khai báo")
case("uni-unknown-unit-suggest", P('''
measure t hours { from = input
	source = "x"
	every = month }
kpi K {
	formula = t
	score = value
}
''' + G + "\n" + ORG), ["error SYN03@2:11"])

# ═══════════════════════════ 7. Ngưỡng & thang (THR, SCL) ═══════════════════════════
case("thr-count", P('''
kpi K {
	formula = tasks.where(done).count() / tasks.count()
	direction = up
	scale = S
	levels = [50%]
}
''' + S + "\n" + G + "\n" + ORG), ["error THR01@6:11"], desc="Scale 3 level cần đúng 2 ngưỡng (ngưỡng vào level 2 và level 3)")
case("thr-direction", P('''
kpi K {
	formula = tasks.where(done).count() / tasks.count()
	direction = up
	scale = S
	levels = [90%, 50%]
}
''' + S + "\n" + G + "\n" + ORG), ["error THR02@6:11"])
case("thr-target-mismatch", P('''
kpi K {
	formula = tasks.where(done).count() / tasks.count()
	direction = up
	scale = S
	levels = [50%, 95%]
	target = 85%
}
''' + S + "\n" + G + "\n" + ORG), ["error THR03@7:11"])
case("thr-missing-direction", P('''
kpi K {
	formula = tasks.where(done).count() / tasks.count()
	scale = S
	levels = [50%, 95%]
}
''' + S + "\n" + G + "\n" + ORG), ["error REQ04@2:1"])
case("scl-gap", P('''
scale S2 {
	level "A" 0%..50%
	level "B" 80%..100% target
	step = 10%
}
kpi K {
	formula = tasks.where(done).count() / tasks.count()
	direction = up
	scale = S2
	levels = [50%]
}
''' + G + "\n" + ORG), ["error SCL01@4:2"])
case("scl-not-multiple-of-step", P('''
scale S2 {
	level "A" 0%..55%
	level "B" 60%..100% target
	step = 10%
}
kpi K {
	formula = tasks.where(done).count() / tasks.count()
	direction = up
	scale = S2
	levels = [50%]
}
''' + G + "\n" + ORG), ["error SCL01@3:2"])
case("scl-one-level", P('''
scale S2 {
	level "A" 0%..100% target
	step = 10%
}
''' + BASE), ["error SCL01@2:1"])
case("scl-two-targets", P('''
scale S2 {
	level "A" 0%..50% target
	level "B" 60%..100% target
	step = 10%
}
''' + BASE), ["error SCL01@4:2"])
case("scl02-grading-gap", P('''
grading G2 {
	"Tốt" >= 80%
	"Kém" < 50%
}
''' + BASE), ["error SCL02@3:2"], desc="Hở điểm giữa 50% và 80%")
case("scl02-grading-no-bottom", P('''
grading G2 {
	"Tốt" >= 80%
	"Đạt" >= 50%
}
''' + BASE), ["error SCL02@4:2"], desc="Không có loại thấp nhất (dòng <)")
case("scl02-grading-gt", P('''
grading G2 {
	"Tốt" > 80%
	"Kém" < 80%
}
''' + BASE), ["error SCL02@3:8", "error SCL02@4:2"])
case("scl02-grading-plain-number", P('''
grading G2 {
	"Tốt" >= 80
	"Kém" < 80
}
''' + BASE), ["error UNI04@3:11", "error UNI04@4:10"], desc="Thang 100 điểm: 80 điểm ghi 80%")
case("scl03-score-out-of-scale", P('''
kpi K {
	formula = tasks.where(done).count() / tasks.count()
	score = value * 2
	scale = S
}
''' + S + "\n" + G + "\n" + ORG), [], desc="score tự do không bị kiểm SCL03 (chỉ levels mới có chứng minh)")

# ═══════════════════════════ 8. Trọng số (WGT) ═══════════════════════════
case("wgt-org-parts", P(G + "\n" + K + '''
org O {
	grading = G
	part a 60% { use K }
	part b 30% { review = {self: 30%, superior: 70%} }
}
'''), ["error WGT01@11:1"])
case("wgt-org-parts-warning", P('''
policy {
	weights_sum_100 = warning
	weights_mismatch = normalize
}
''' + G + "\n" + K + '''
org O {
	grading = G
	part a 60% { use K }
	part b 30% { review = {self: 30%, superior: 70%} }
}
'''), ["warning WGT01@15:1"])
case("wgt-policy-missing-mismatch", P('''
policy {
	weights_sum_100 = warning
}
''' + BASE), ["error POL01@2:1"])
case("wgt-kpi-pct-sum", P(G + "\n" + K + '''
kpi K2 {
	formula = tasks.where(onTime).count() / tasks.count()
	score = value
}
org O {
	grading = G
	part a 100% {
		use K weight 60%
		use K2 weight 30%
	}
}
'''), ["error WGT02@17:2"])
case("wgt-points-ok", P(G + "\n" + K + '''
kpi K2 {
	formula = tasks.where(onTime).count() / tasks.count()
	score = value
}
org O {
	grading = G
	part a 100% {
		use K weight 3
		use K2 weight 1
	}
}
'''), [], desc="Điểm quan trọng 1..3 tự chia tỷ lệ")
case("wgt-points-out-of-range", P(G + "\n" + K + '''
org O {
	grading = G
	part a 100% {
		use K weight 5
	}
}
'''), ["error WGT05@14:16"])
case("wgt-mixed", P(G + "\n" + K + '''
kpi K2 {
	formula = tasks.where(onTime).count() / tasks.count()
	score = value
}
org O {
	grading = G
	part a 100% {
		use K weight 2
		use K2 weight 50%
	}
}
'''), ["error WGT05@17:2"])
case("wgt-review-sum", P(G + '''
org O {
	grading = G
	part a 100% { review = {self: 30%, superior: 60%} }
}
'''), ["error WGT04@9:25"])
case("wgt-review-role-unknown", P(G + '''
org O {
	grading = G
	part a 100% { review = {self: 30%, boss: 70%} }
}
'''), ["error REQ05@9:37"])
case("wgt-review-param", P('''
param tuDanhGia = 30% in 0%..50%
''' + G + '''
template T for title == "CV" {
	grading = G
	part a 100% { review = {self: tuDanhGia, manager: 100% - tuDanhGia} }
}
'''), ["warning QUA01@8:1"], desc="Tỷ lệ tự đánh giá là tham số")
case("wgt-too-many-kpis", P('''
policy { max_kpis_per_part = 2 }
''' + G + "\n" + K + '''
kpi K2 {
	formula = tasks.where(onTime).count() / tasks.count()
	score = value
}
kpi K3 {
	formula = tasks.where(key).count() / tasks.count()
	score = value
}
org O {
	grading = G
	part a 100% {
		use K
		use K2
		use K3
	}
}
'''), ["warning WGT06@22:2"])
case("wgt-qualitative-max", P(G + "\n" + K + '''
org O {
	grading = G
	part a 40% { use K }
	part b 60% { review = {self: 30%, superior: 70%} }
}
'''), ["warning QUA01@11:1"])

# ═══════════════════════════ 9. Tham số (PAR) ═══════════════════════════
case("par-default-out-of-range", P('param a = 60% in 0%..50%\n' + BASE), ["error PAR02@2:11", "warning USE01@2"])
case("par-override-ok", P('''
param tuDanhGia = 30% in 0%..50%
''' + G + '''
template T for title == "CV" {
	grading = G
	part a 100% { review = {self: tuDanhGia, manager: 100% - tuDanhGia} }
}
'''), ["warning QUA01@8:1"], params={"tuDanhGia": "40%"})
case("par-override-out-of-range", P('''
param tuDanhGia = 30% in 0%..50%
''' + G + '''
template T for title == "CV" {
	grading = G
	part a 100% { review = {self: tuDanhGia, manager: 100% - tuDanhGia} }
}
'''), ["error PAR02", "warning QUA01@8:1"], params={"tuDanhGia": "60%"})
case("par-override-unknown", P(BASE), ["error PAR01"], params={"khongCo": "1"})
case("par-override-wrong-unit", P('param han = 48 hour\n' + G + '''
kpi K {
	formula = tasks.where(done && daysLate < han).count() / tasks.count()
	score = value
}
''' + ORG), ["error UNI03"], params={"han": "5 VND"})
case("par-override-converts-unit", P('param han = 48 hour\n' + G + '''
kpi K {
	formula = tasks.where(done && daysLate < han).count() / tasks.count()
	score = value
}
''' + ORG), [], params={"han": "2 day"})
case("par-override-std", P('import "kpil/nd335"\n' + G + '''
template T for title == "CV" {
	grading = G
	part a 100% { use nd335.ChatLuong }
}
'''), [], params={"nd335.mucTruMoiLoi": "30%"})
case("par-override-std-unknown", P('import "kpil/nd335"\n' + G + '''
template T for title == "CV" {
	grading = G
	part a 100% { use nd335.ChatLuong }
}
'''), ["error PAR01"], params={"nd335.khongCo": "30%"})
case("par-range-unit-mismatch", P('param a = 30% in 0 hour..1 hour\n' + BASE), ["error UNI03@2:18", "warning USE01@2"])
case("par-range-inverted", P('param a = 30% in 50%..0%\n' + BASE), ["error PAR02@2:18", "warning USE01@2"])

# ═══════════════════════════ 10. Yêu cầu (REQ) ═══════════════════════════
case("req-input-no-source", P('''
measure m task {
	from = input
	every = month
}
kpi K2 {
	formula = m / tasks.count()
	score = value
}
''' + G + '''
org O {
	grading = G
	part p 100% { use K2 }
}
'''), ["error REQ01@2:1"])
case("req-input-no-every", P('''
measure m task {
	from = input
	source = "Sổ"
}
kpi K2 {
	formula = m / tasks.count()
	score = value
}
''' + G + '''
org O {
	grading = G
	part p 100% { use K2 }
}
'''), ["error REQ02@2:1"])
case("req-bad-every", P('''
measure m task {
	from = input
	source = "Sổ"
	every = daily
}
kpi K2 {
	formula = m / tasks.count()
	score = value
}
''' + G + '''
org O {
	grading = G
	part p 100% { use K2 }
}
'''), ["error REQ02@5:10"])
case("req-source-off", P('''
policy { require_source = off }
measure m task {
	from = input
	every = month
}
kpi K2 {
	formula = m / tasks.count()
	score = value
}
''' + G + '''
org O {
	grading = G
	part p 100% { use K2 }
}
'''), [])
case("req-no-scoring", P('''
kpi K {
	formula = tasks.where(done).count() / tasks.count()
}
''' + G + "\n" + ORG), ["error REQ03@2:1"])
case("req-two-scorings", P('''
kpi K {
	formula = tasks.where(done).count() / tasks.count()
	score = value
	review = {self: 30%, manager: 70%}
}
''' + G + "\n" + ORG), ["error SYN04@2:1"])
case("req-no-grading", P(K + '''
org O {
	part p 100% { use K }
}
'''), ["error REQ04@6:1"])
case("req-no-parts", P(G + '''
org O {
	grading = G
}
'''), ["error REQ04@7:1"])
case("req-empty-part", P(G + '''
org O {
	grading = G
	part p 100% { }
}
'''), ["error REQ03@9:2"])

# ═══════════════════════════ 11. Template (TPL) & cảnh báo ═══════════════════════════
case("tpl-overlap", P(G + '''
template A for title in ["CV", "CVC"] {
	grading = G
	part p 100% { review = {self: 30%, manager: 70%} }
}
template B for title in ["CVC", "CVCC"] {
	grading = G
	part p 100% { review = {self: 30%, manager: 70%} }
}
'''), ["error TPL01@11:1", "warning QUA01@7:1", "warning QUA01@11:1"])
case("tpl-capped-by", P(G + "\n" + K + "\n" + ORG + '''
template T for title == "TP" {
	grading = G
	capped_by = org
	part p 100% { review = {self: 30%, manager: 70%} }
}
'''), ["warning QUA01@17:1"])
case("use-unused", P('param a = 1\nmeasure m task {\n from = tasks.count()\n}\n' + BASE), ["warning USE01@2", "warning USE01@3"])
case("use-unused-off", P('policy { unused = off }\nparam a = 1\n' + BASE), [])
case("frq-kpi-faster-than-measure", P('''
measure m task {
	from = input
	source = "Sổ"
	every = quarter
}
kpi K2 {
	formula = m / tasks.count()
	score = value
	every = month
}
''' + G + '''
org O {
	grading = G
	part p 100% { use K2 }
}
'''), ["warning FRQ01@10:10"])

# ═══════════════════════════ 12. Chấm điểm (SCORE) ═══════════════════════════
PEOPLE = '''people:
  - {id: cv1, name: "Chuyên viên 1", title: CV, unit: A, scope: none, manager: tp}
  - {id: cv2, name: "Chuyên viên 2", title: CV, unit: A, scope: none, manager: tp}
  - {id: tp, name: "Trưởng phòng", title: TP, unit: A, scope: unit, manager: pct}
  - {id: pct, name: "Phó trưởng đơn vị", title: PCT, unit: "", scope: pct}
'''
def D(tasks="", extra="", people=PEOPLE):
    return ("kpil_data: 2\nperiod: {from: 2026-01-01, to: 2026-12-31}\nas_of: 2026-12-31\n" + people +
            "tasks:\n" + textwrap.dedent(tasks).strip("\n") + "\n" + textwrap.dedent(extra).strip("\n") + "\n")

T4 = '''
  - {code: T1, unit: A, owner: cv1, pct: pct, status: done, due: 2026-03-01, done: 2026-02-20}
  - {code: T2, unit: A, owner: cv1, pct: pct, status: done, due: 2026-03-01, done: 2026-03-10, delays: 1}
  - {code: T3, unit: A, owner: cv2, pct: pct, status: done, due: 2026-06-01, done: 2026-05-01, errors: 2}
  - {code: T4, unit: A, owner: cv2, pct: pct, status: doing, due: 2026-09-01}
'''
case("score-simple-ratio", P(BASE), [], data=D(T4), data_diags=[],
     scores={"org": 0.75}, grades={"org": "Đạt"}, items={"org/p/K": {"value": 75, "score": 0.75}},
     desc="3/4 việc xong → 75% → Đạt. value ghi theo đơn vị hiển thị của KPI (75 nghĩa là 75%)")
case("score-levels-interpolation", P('''
kpi K {
	formula = tasks.where(done).count() / tasks.count()
	direction = up
	scale = S
	levels = [50%, 80%]
}
''' + S + "\n" + G + "\n" + ORG), [], data=D(T4), data_diags=[],
     items={"org/p/K": {"value": 75, "level": 2, "score": 0.9}},
     desc="75% ≥ ngưỡng vào Đạt (50%), < ngưỡng vào Giỏi (80%): nội suy 70% + (25/30)·30% = 95%, làm tròn xuống theo step 10% → 90%")
case("score-levels-at-threshold", P('''
kpi K {
	formula = tasks.where(done).count() / tasks.count()
	direction = up
	scale = S
	levels = [50%, 75%]
}
''' + S + "\n" + G + "\n" + ORG), [], data=D(T4), data_diags=[],
     items={"org/p/K": {"value": 75, "level": 3, "score": 1.1}},
     desc="Đúng bằng ngưỡng thì thuộc level cao hơn (Giỏi, điểm từ 110%)")
case("score-levels-down", P('''
kpi K {
	formula = tasks.where(overdue).count() / tasks.count()
	direction = down
	scale = S
	levels = [50%, 20%]
}
''' + S + "\n" + G + "\n" + ORG), [], data=D('''
  - {code: T1, unit: A, owner: cv1, status: done, due: 2026-03-01, done: 2026-02-20}
  - {code: T2, unit: A, owner: cv1, status: done, due: 2026-03-01, done: 2026-03-10}
  - {code: T3, unit: A, owner: cv2, status: done, due: 2026-06-01, done: 2026-05-01}
  - {code: T4, unit: A, owner: cv2, status: doing, due: 2026-09-01}
'''), data_diags=[], items={"org/p/K": {"value": 25, "level": 2, "score": 0.9}},
     desc="direction = down: 25% quá hạn, ngưỡng vào Đạt 50%, vào Giỏi 20%")
case("score-points-weights", P(G + "\n" + K + '''
kpi K2 {
	formula = tasks.where(onTime).count() / tasks.count()
	score = value
}
org O {
	grading = G
	part a 100% {
		use K weight 3
		use K2 weight 1
	}
}
'''), [], data=D(T4), data_diags=[], scores={"org": 0.6875},
     desc="K=75% (×3), K2=50% (×1): (2.25+0.5)/4 = 68.75%")
case("score-review-org", P(G + "\n" + K + '''
org O {
	grading = G
	part a 70% { use K }
	part b 30% { review = {self: 40%, superior: 60%} }
}
'''), [], data=D(T4, '''
reviews:
  org:
    b: {self: 90%, superior: 80%}
'''), data_diags=[], scores={"org": 0.777}, parts={"org/b": 0.84},
     desc="0.7×75% + 0.3×(0.4×90% + 0.6×80%) = 77.7%")
case("score-review-missing", P(G + "\n" + K + '''
org O {
	grading = G
	part a 70% { use K }
	part b 30% { review = {self: 40%, superior: 60%} }
}
'''), [], data=D(T4), data_diags=["error DAT02"], scores={"org": 0.75}, parts={"org/b": None},
     data_refs=["DAT02 review:b:self, superior"],
     desc="Thiếu điểm đánh giá: part bị loại, tổng chia lại trên phần còn lại")
case("score-nd335-person", P('import "kpil/nd335"\n' + '''
template CV for title == "CV" {
	grading = nd335.XepLoai
	part ketQua 100% {
		score = mean(SoLuong, ChatLuong, TienDo)
		use nd335.SoLuong
		use nd335.ChatLuong
		use nd335.TienDo
	}
}
'''), [], data=D(T4.replace("cv2", "cv1").replace("owner: cv1, pct: pct, status: done, due: 2026-06-01", "owner: cv1, pct: pct, status: done, due: 2026-06-01"),
     people='''people:
  - {id: cv1, name: "Chuyên viên 1", title: CV, unit: A, scope: none}
'''), data_diags=[],
     items={"cv1/ketQua/nd335.SoLuong": {"score": 0.75}, "cv1/ketQua/nd335.ChatLuong": {"score": 0.8333333333333334},
            "cv1/ketQua/nd335.TienDo": {"score": 0.9166666666666666}},
     scores={"cv1": 0.8333333333333334}, grades={"cv1": "Hoàn thành tốt nhiệm vụ"},
     desc="a=3/4; b=mean(1,1,0.5)=83.3%; c=mean(1,0.75,1)=91.7%; KPI=(a+b+c)/3")
case("score-nd335-param-override", P('import "kpil/nd335"\n' + '''
template CV for title == "CV" {
	grading = nd335.XepLoai
	part ketQua 100% {
		use nd335.ChatLuong
	}
}
'''), [], params={"nd335.mucTruMoiLoi": "50%"}, data=D('''
  - {code: T1, unit: A, owner: cv1, status: done, due: 2026-03-01, done: 2026-02-20}
  - {code: T3, unit: A, owner: cv1, status: done, due: 2026-06-01, done: 2026-05-01, errors: 1}
''', people='''people:
  - {id: cv1, name: "Chuyên viên 1", title: CV, unit: A, scope: none}
'''), data_diags=[], scores={"cv1": 0.75}, desc="Mỗi lỗi trừ 50%: mean(1, 0.5) = 75%")
case("score-manager-review-template", P('''
param tuDanhGia = 30% in 0%..50%
''' + G + '''
template T for title == "CV" {
	grading = G
	part a 100% { review = {self: tuDanhGia, manager: 100% - tuDanhGia} }
}
'''), ["warning QUA01"], params={"tuDanhGia": "40%"}, data=D("", '''
reviews:
  cv1:
    a: {self: 100%, manager: 50%}
  cv2:
    a: {self: 90%, manager: 90%}
''', people='''people:
  - {id: cv1, name: "Chuyên viên 1", title: CV, unit: A, scope: none, manager: tp}
  - {id: cv2, name: "Chuyên viên 2", title: CV, unit: A, scope: none, manager: tp}
'''), data_diags=[], scores={"cv1": 0.7, "cv2": 0.9}, desc="Tham số 30/70 → 40/60 truyền từ ngoài")
case("score-template-no-match", P(G + '''
template T for title == "CV" {
	grading = G
	part a 100% { review = {self: 30%, manager: 70%} }
}
'''), ["warning QUA01"], data=D("", '''
reviews:
  cv1:
    a: {self: 80%, manager: 80%}
  cv2:
    a: {self: 80%, manager: 80%}
'''), data_diags=["warning TPL02", "warning TPL02"], scores={"cv1": 0.8, "cv2": 0.8})
case("score-input-measure", P('''
measure soTruong task {
	from = input
	source = "Báo cáo Sở"
	every = quarter
}
kpi K {
	formula = soTruong / plan(soTruong)
	score = min(value, 120%)
}
''' + G + "\n" + ORG), [], data=D("", '''
measures:
  soTruong: {actual: 90, plan: 100}
'''), data_diags=[], scores={"org": 0.9})
case("score-input-missing", P('''
measure soTruong task {
	from = input
	source = "Báo cáo Sở"
	every = quarter
}
kpi K {
	formula = soTruong / plan(soTruong)
	score = min(value, 120%)
}
''' + G + "\n" + ORG), [], data=D(""), data_diags=["error DAT02"], scores={"org": None},
     data_refs=["DAT02 measure:soTruong:actual"])
case("score-evidence-required", P('''
measure soTruong task {
	from = input
	source = "Báo cáo Sở"
	every = quarter
	evidence = required
}
kpi K {
	formula = soTruong / plan(soTruong)
	score = min(value, 120%)
}
''' + G + "\n" + ORG), [], data=D("", '''
measures:
  soTruong: {actual: 90, plan: 100}
'''), data_diags=["error DAT04"], scores={"org": None}, data_refs=["DAT04 measure:soTruong:actual"],
     desc="Thiếu minh chứng bắt buộc: số không được tính")
case("score-evidence-given", P('''
measure soTruong task {
	from = input
	source = "Báo cáo Sở"
	every = quarter
	evidence = required
}
kpi K {
	formula = soTruong / plan(soTruong)
	score = min(value, 120%)
}
''' + G + "\n" + ORG), [], data=D("", '''
measures:
  soTruong: {actual: 90, plan: 100, evidence: "gs://bucket/2026/truong.pdf"}
'''), data_diags=[], scores={"org": 0.9})
case("score-division-by-zero", P(BASE), [], data=D(""), data_diags=["warning DAT03"], scores={"org": None},
     data_refs=["DAT03 tasks"], desc="Mẫu số là số việc bằng 0: ref.kind = tasks")
case("score-unknown-measure-in-data", P(BASE), [], data=D(T4, '''
measures:
  khongCo: 5
'''), data_diags=["warning DAT05"], scores={"org": 0.75}, data_refs=["DAT05 measure:khongCo:unknown"])
case("score-input-with-unit", P('''
measure tien VND {
	from = input
	source = "KH-TC"
	every = month
}
kpi K {
	formula = tien / plan(tien)
	score = min(value, 100%)
}
''' + G + "\n" + ORG), [], data=D("", '''
measures:
  tien: {actual: "4.5e9 VND", plan: "5000 (1000000 VND)"}
'''.replace('"5000 (1000000 VND)"', '"5e9 VND"')), data_diags=[], scores={"org": 0.9})
case("score-input-wrong-unit", P('''
measure tien VND {
	from = input
	source = "KH-TC"
	every = month
}
kpi K {
	formula = tien / plan(tien)
	score = min(value, 100%)
}
''' + G + "\n" + ORG), [], data=D("", '''
measures:
  tien: {actual: "45 hour", plan: "5e9 VND"}
'''), data_diags=["error DAT01"], scores={"org": None},
     data_refs=["DAT01 measure:tien:actual"])
case("score-capped-by-org", P(G + "\n" + K + "\n" + ORG + '''
template T for title == "TP" {
	grading = G
	capped_by = org
	part p 100% { review = {self: 30%, manager: 70%} }
}
'''), ["warning QUA01"], data=D(T4, '''
reviews:
  tp:
    p: {self: 100%, manager: 90%}
''', people='''people:
  - {id: tp, name: "Trưởng phòng", title: TP, unit: A, scope: unit, manager: pct}
'''), data_diags=["info CAP01"], grades={"org": "Đạt", "tp": "Đạt"}, scores={"tp": 0.93},
     desc="Trưởng phòng 93% (Tốt) nhưng tổ chức chỉ Đạt → hạ xuống Đạt")
case("score-quota", P('''
grading G {
	"Tốt" >= 80%
	"Đạt" >= 50%
	"Kém" < 50%
	limit "Tốt" <= 50% of "Đạt"
}
template T for title == "CV" {
	grading = G
	part a 100% { review = {self: 30%, manager: 70%} }
}
'''), ["warning QUA01"], data=D("", '''
reviews:
  cv1: {a: {self: 90%, manager: 90%}}
  cv2: {a: {self: 90%, manager: 90%}}
  cv3: {a: {self: 60%, manager: 60%}}
''', people='''people:
  - {id: cv1, name: "A", title: CV, unit: A, scope: none, manager: tp}
  - {id: cv2, name: "B", title: CV, unit: A, scope: none, manager: tp}
  - {id: cv3, name: "C", title: CV, unit: A, scope: none, manager: tp}
'''), data_diags=["warning QTA01"], grades={"cv1": "Tốt", "cv2": "Tốt", "cv3": "Đạt"},
     desc="2 người Tốt nhưng tối đa 50% × 1 người Đạt = 0: cảnh báo, không tự hạ loại")
case("score-tag-filter", P('''
kpi K {
	formula = tasks.where(tag("NQ57") && done).count() / tasks.where(tag("NQ57")).count()
	score = value
}
''' + G + "\n" + ORG), [], data=D('''
  - {code: T1, unit: A, owner: cv1, status: done, due: 2026-03-01, done: 2026-02-20, tags: [NQ57]}
  - {code: T2, unit: A, owner: cv1, status: doing, due: 2026-11-01, tags: [NQ57, NQ71]}
  - {code: T3, unit: A, owner: cv2, status: doing, due: 2026-06-01}
'''), data_diags=[], scores={"org": 0.5})
case("score-cancelled-excluded", P('''
kpi K {
	formula = tasks.where(done).count() / tasks.where(!cancelled).count()
	score = value
}
''' + G + "\n" + ORG), [], data=D('''
  - {code: T1, unit: A, owner: cv1, status: done, due: 2026-03-01, done: 2026-02-20}
  - {code: T2, unit: A, owner: cv1, status: cancelled, due: 2026-03-01}
'''), data_diags=[], scores={"org": 1.0})
case("score-period-filter", P(BASE), [], data=D('''
  - {code: T1, unit: A, owner: cv1, status: done, due: 2026-03-01, done: 2026-02-20}
  - {code: T0, unit: A, owner: cv1, status: done, due: 2025-03-01, done: 2025-02-20}
  - {code: T9, unit: A, owner: cv1, status: doing, due: 2025-11-01}
  - {code: T8, unit: A, owner: cv1, status: done, due: 2025-12-01, done: 2026-01-05}
'''), data_diags=[], scores={"org": 0.6666666666666666},
     desc="T0 thuộc kỳ trước (bỏ); T9 quá hạn từ kỳ trước vẫn mở (tính); T8 xong trong kỳ (tính)")
case("score-is-managed", P('import "kpil/nd335"\n' + '''
template L for title in ["TP", "PCT"] {
	grading = nd335.XepLoai
	part d 100% { use nd335.LinhVucPhuTrach }
}
'''), [], data=D('''
  - {code: T1, unit: A, owner: cv1, pct: pct, status: done, due: 2026-03-01, done: 2026-02-20}
  - {code: T2, unit: A, owner: cv1, pct: pct, status: done, due: 2026-03-01, done: 2026-03-10}
  - {code: T3, unit: B, owner: x, pct: pct, status: done, due: 2026-06-01, done: 2026-05-01}
  - {code: T4, unit: B, owner: x, pct: pct2, status: done, due: 2026-06-01, done: 2026-05-01}
''', people='''people:
  - {id: tp, name: "Trưởng phòng A", title: TP, unit: A, scope: unit}
  - {id: pct, name: "Phó trưởng đơn vị", title: PCT, unit: "", scope: pct}
'''), data_diags=[], scores={"tp": 0.5, "pct": 0.6666666666666666},
     desc="TP quản lý việc của phòng A (1/2 đúng hạn); PCT quản lý việc mình phụ trách (2/3)")
case("score-coalesce", P('''
kpi A {
	formula = tasks.where(tag("NQ") && done).count() / tasks.where(tag("NQ")).count()
	score = value
}
''' + G + "\n" + K + '''
org O {
	grading = G
	part p 100% {
		score = coalesce(K * 50% + A * 50%, K)
		use K
		use A
	}
}
'''), [], data=D(T4), data_diags=["warning DAT03"], scores={"org": 0.75},
     desc="A không tính được (không có việc gắn tag NQ) → dùng nhánh thay thế")
case("score-data-params", P('''
param tuDanhGia = 30% in 0%..50%
''' + G + '''
template T for title == "CV" {
	grading = G
	part a 100% { review = {self: tuDanhGia, manager: 100% - tuDanhGia} }
}
'''), ["warning QUA01"], data=D("", '''
params:
  tuDanhGia: 50%
reviews:
  cv1:
    a: {self: 100%, manager: 50%}
''', people='''people:
  - {id: cv1, name: "Chuyên viên 1", title: CV, unit: A, scope: none, manager: tp}
'''), data_diags=[], scores={"cv1": 0.75}, desc="Tham số ghi trong tệp số liệu")

# ═══════════════════════════ 13. Bổ sung ═══════════════════════════
case("uni-compound-unit-needs-parens", P('''
unit employee
param x = 80000 VND/employee
''' + BASE), ["error SYN03@3:21", "warning USE01@3"], desc="Đơn vị ghép sau số phải đặt trong ngoặc: 80000 (VND/employee)")
case("uni-compound-unit-ok", P('''
unit employee
param x = 80000 (VND/employee)
measure tien VND { from = input
	source = "x"
	every = month }
measure nguoi employee { from = input
	source = "x"
	every = month }
kpi K2 {
	formula = tien / nguoi
	direction = up
	scale = S
	levels = [x, 2 * x]
}
''' + S + "\n" + G + '''
org O {
	grading = G
	part p 100% { use K2 }
}
'''), [], desc="Tham số mang đơn vị ghép dùng làm ngưỡng")
case("score-target-input", P('''
measure baiViet task {
	from = input
	source = "Ban biên tập"
	every = month
	scope = person
}
kpi BaiViet {
	formula = baiViet
	target = input
	score = min(value / target, 120%)
}
''' + G + '''
template T for title == "CV" {
	grading = G
	part p 100% { use BaiViet }
}
'''), [], data=D("", '''
person_measures:
  cv1: {baiViet: 12}
  cv2: {baiViet: 6}
targets:
  cv1: {BaiViet: 10}
  cv2: {BaiViet: 8}
''', people='''people:
  - {id: cv1, name: "A", title: CV, unit: A, scope: none}
  - {id: cv2, name: "B", title: CV, unit: A, scope: none}
'''), data_diags=[], scores={"cv1": 1.2, "cv2": 0.75}, desc="Số của từng người (scope = person) và mục tiêu riêng (target = input)")
case("score-person-measure-in-org", P('''
measure baiViet task {
	from = input
	source = "Ban biên tập"
	every = month
	scope = person
}
kpi BaiViet {
	formula = baiViet
	score = min(value / 10 task, 120%)
}
''' + G + '''
org O {
	grading = G
	part p 100% { use BaiViet }
}
'''), ["error CTX01@19:16"], desc="Measure của từng người không dùng trong org")
case("score-days-late", P('''
kpi Tre {
	formula = tasks.where(done).mean(daysLate)
	unit = day
	direction = down
	scale = S
	levels = [10, 0]
}
''' + S + "\n" + G + '''
org O {
	grading = G
	part p 100% { use Tre }
}
'''), [], data=D('''
  - {code: T1, unit: A, owner: cv1, status: done, due: 2026-03-01, done: 2026-03-11}
  - {code: T2, unit: A, owner: cv1, status: done, due: 2026-03-01, done: 2026-02-20}
'''), data_diags=[], items={"org/p/Tre": {"value": 5, "level": 2}}, desc="Số ngày trễ bình quân: (10 + 0)/2 = 5 ngày")
case("score-sum-weight", P('''
kpi K {
	formula = tasks.where(done).sum(weight) / tasks.sum(weight)
	score = value
}
''' + G + "\n" + ORG), [], data=D('''
  - {code: T1, unit: A, owner: cv1, status: done, due: 2026-03-01, done: 2026-02-20, weight: 3}
  - {code: T2, unit: A, owner: cv1, status: doing, due: 2026-11-01}
'''), data_diags=[], scores={"org": 0.75}, desc="Hệ số quy đổi sản phẩm: 3/(3+1)")
case("score-kpi-review-in-template", P('''
kpi DoanKet "Năng lực tập hợp, đoàn kết" {
	review = { self: 30%, manager: 70% }
	descriptions = ["Kém", "Đạt", "Tốt"]
}
kpi K {
	formula = tasks.where(isOwner && done).count() / tasks.where(isOwner).count()
	score = value
}
''' + G + '''
template T for title == "TP" {
	grading = G
	part p 100% {
		use K
		use DoanKet
	}
}
'''), [], data=D(T4.replace("cv1", "tp"), '''
reviews:
  tp:
    DoanKet: {self: 100%, manager: 80%}
''', people='''people:
  - {id: tp, name: "Trưởng phòng", title: TP, unit: A, scope: unit, manager: pct}
'''), data_diags=[], items={"tp/p/DoanKet": {"score": 0.86}, "tp/p/K": {"score": 1.0}}, scores={"tp": 0.93},
     desc="KPI chấm tay nằm cùng part với KPI tính tự động")
case("score-review-bare-number", P(G + '''
org O {
	grading = G
	part a 100% { review = {self: 40%, superior: 60%} }
}
'''), ["warning QUA01"], data=D("", '''
reviews:
  org:
    a: {self: 90, superior: 80%}
'''), data_diags=["error DAT01"], scores={"org": None}, desc="Điểm chấm tay phải ghi bằng %")
case("score-data-unknown-person", P(BASE), [], data=D(T4, '''
reviews:
  khongCo:
    p: {self: 90%}
'''), data_diags=["warning DAT05"], scores={"org": 0.75}, data_refs=["DAT05 person:khongCo:reviews"])

# ═══════════════════════════ v3: doc, what/basis, watch, có/không, agg, proof ═══════════════════════════
DOCS = '''doc KH "Kế hoạch năm" {
	number = "QĐ 1/QĐ-X"
	url = "https://example.org/kh"
}
doc LUAT "Luật"'''
case("doc-basis-ok", P(DOCS + "\n" + G + '''
kpi K "Tỷ lệ xong" {
	what = "Việc đã xong trên tổng số việc"
	basis = [KH("PL2 mục 3"), LUAT]
	formula = tasks.where(done).count() / tasks.count()
	score = value
}
org O {
	grading = G
	part p 100% {
		what = "Kết quả"
		basis = [KH]
		use K
	}
}
'''), [], desc="doc có hoặc không có thân; basis là tên doc, có thể kèm vị trí")
case("doc-basis-unknown", P(DOCS + "\n" + G + '''
kpi K {
	basis = [KHH, G, KH(1)]
	formula = tasks.where(done).count() / tasks.count()
	score = value
}
''' + ORG), ["warning USE01@2:1", "warning USE01@6:1", "error REF01@13:11", "error REF01@13:16", "error TYP02@13:19"],
     desc="basis nhắc tên không phải doc (gợi ý tên gần đúng); vị trí phải là chuỗi; doc không ai dùng là USE01")
case("doc-what-not-string", P(G + '''
kpi K {
	what = 1
	formula = tasks.where(done).count() / tasks.count()
	score = value
}
''' + ORG), ["error TYP01@8:9"])
case("doc-require-basis", P('''
policy {
	require_basis = warning
}
doc KH "Kế hoạch"
''' + G + '''
kpi K {
	what = "Việc đã xong"
	formula = tasks.where(done).count() / tasks.count()
	score = value
}
kpi K2 {
	what = "Đủ cả hai"
	basis = [KH]
	formula = tasks.where(done).count() / tasks.count()
	score = value
}
unit truong
measure m "Số trường" truong {
	from = input
	every = year
	source = "Báo cáo"
}
org O {
	grading = G
	part p 100% {
		use K
		use K2
		kpi L {
			formula = m / plan(m)
			score = value
		}
	}
}
'''), ["warning DOC01@11:1", "warning DOC01@23:1", "warning DOC01@33:3"], desc="policy require_basis: KPI và measure được dùng mà thiếu what hoặc basis (mặc định luật này tắt)")
case("doc-param-body", P('''
param muc "Mục tiêu" = 90% in 50%..100% {
	what = "Mức đạt yêu cầu"
	color = 1
}
''' + G + "\n" + K.replace("score = value", "score = min(value / muc, 1)") + "\n" + ORG), ["error SYN04@4:2"],
     desc="param có thể có thân { what, basis, note }")
case("watch-ok", P(G + "\n" + K + '''
kpi QuaHan "Việc quá hạn" {
	formula = tasks.where(overdue).count()
	score = min(value / (1 task), 1)
}
org O {
	grading = G
	watch = [QuaHan]
	part p 100% {
		use K
	}
}
'''), [], data=D(T4), data_diags=[], scores={"org": 0.75},
     desc="watch: chỉ báo theo dõi, được tính và hiện nhưng không vào điểm; KPI chỉ nằm trong watch vẫn là đã dùng")
case("watch-errors", P(G + "\n" + K + '''
kpi R {
	review = {self: 100%}
}
kpi Q {
	formula = tasks.where(isOwner).count()
	score = min(value / (1 task), 1)
}
org O {
	grading = G
	watch = [K, R, Q, khong, K]
	part p 100% {
		use K
	}
}
'''), ["error TYP01@20:14", "error CTX01@20:17", "error REF01@20:20", "error REF02@20:27"], desc="watch: tên phải là kpi có formula, không dùng KPI cá nhân trong org, không ghi trùng")
case("param-bool", P(G + '''
param chat "Chặt: cần ngày xong" = false
kpi K {
	formula = tasks.where(done && (onTime || !chat)).count() / tasks.count()
	score = value
}
''' + ORG), [], data=D(T4 + "\n  - {code: T5, unit: A, owner: cv1, status: done, due: 2026-03-01}"), data_diags=["warning DAT06"],
     data_refs=["DAT06 task:T5:done"], items={"org/p/K": {"value": 80, "score": 0.8}}, desc="Tham số có/không dùng làm điều kiện; việc xong thiếu ngày xong là cảnh báo DAT06")
case("param-bool-override", P(G + '''
param chat "Chặt" = false
kpi K {
	formula = tasks.where(done && (onTime || !chat)).count() / tasks.count()
	score = value
}
''' + ORG), [], params={"chat": "true"}, data=D(T4), data_diags=[],
     items={"org/p/K": {"value": 50, "score": 0.5}}, desc="Truyền true/false từ ngoài: chat = true thì chỉ việc có ngày xong không muộn hơn hạn")
case("param-bool-bad", P(G + '''
param chat = true in 0..1
kpi K {
	formula = tasks.where(done).count() / tasks.count()
	score = min(value / chat, 1)
}
''' + ORG), ["error PAR02@7:22", "error TYP01@10:20"], desc="Tham số có/không không có khoảng, không dùng làm số")
case("param-bool-override-bad", P(G + '''
param chat = false
kpi K {
	formula = tasks.where(done && !chat).count() / tasks.count()
	score = value
}
''' + ORG), ["error PAR02"], params={"chat": "1"})
case("task-proof", P(G + '''
kpi K {
	formula = tasks.where(done && proof).count() / tasks.where(done).count()
	score = value
}
''' + ORG), [], data=D(T4.replace("done: 2026-02-20}", "done: 2026-02-20, proof: true}")).replace("kpil_data: 2", "kpil_data: 3"), data_diags=[],
     items={"org/p/K": {"value": 100 / 3, "score": 1 / 3}}, desc="Trường proof: việc có minh chứng sản phẩm")
MAGG = '''
unit su
measure suCo "Sự cố" su {
	from = input
	every = month
	agg = AGG
	source = "Báo cáo"
}
kpi K {
	formula = suCo
	score = min(value / (10 su), 1)
}
''' + ORG
MDATA = '''
measures:
  suCo:
    periods:
      - {period: 2026-01, actual: 2}
      - {period: 2026-02, actual: 3}
      - {period: 2026-03}
      - {period: 2026-04, actual: 5}
'''
for agg, val in (("sum", 10), ("mean", 10 / 3), ("last", 5), ("max", 5), ("min", 2)):
    case("measure-agg-" + agg, P(G + MAGG.replace("AGG", agg)), [], data=D(T4, MDATA), data_diags=[],
         items={"org/p/K": {"value": val}}, desc=f"agg = {agg}: gộp các kỳ trong periods (kỳ thiếu số thì bỏ qua)")
case("measure-agg-bad", P(G + MAGG.replace("AGG", "avg").replace("formula = suCo", "formula = suCo + tu * (1 su) / (1 task)") + '''
measure tu "Tự tính" task {
	from = tasks.count()
	agg = sum
}
'''), ["error SYN04@11:8", "error SYN04@26:8"])
case("measure-agg-evidence", P(G + MAGG.replace("AGG", "sum").replace('source = "Báo cáo"', 'source = "Báo cáo"\n\tevidence = required')), [],
     data=D(T4, MDATA.replace("actual: 2}", "actual: 2, evidence: a.pdf}")), data_diags=["error DAT04"], scores={"org": None},
     desc="evidence = required: mọi kỳ được gộp phải có minh chứng")

# ═══════════════════════════ ghi ra đĩa ═══════════════════════════
# ── v3: chẩn đoán số liệu có ref (SPEC §13.1) ──
case("score-division-by-plan-zero", P('''
measure soTruong task {
	from = input
	source = "Báo cáo Sở"
	every = quarter
}
kpi K {
	formula = soTruong / plan(soTruong)
	score = min(value, 120%)
}
''' + G + "\n" + ORG), [], data=D("", '''
measures:
  soTruong: {actual: 90, plan: 0}
'''), data_diags=["warning DAT03"], scores={"org": None}, data_refs=["DAT03 measure:soTruong:plan"],
     desc="Mẫu số là kế hoạch của measure bằng 0: ref chỉ tới measure, field = plan")

case("score-data-task-person-refs", P(BASE), [], data=D(T4 + '''
  - {code: T1, name: "Việc trùng mã", unit: A, owner: cv1, status: done, due: 2026-03-01, done: 2026-02-20}
  - {code: T5, name: "Báo cáo quý", unit: A, owner: cv1, status: xong, due: 2026-03-01}
  - {code: T6, name: "Việc thiếu hạn", unit: A, owner: cv2, status: doing}
  - {code: T7, name: "Việc xong thiếu ngày", unit: A, owner: cv2, status: done, due: 2026-03-01}
''', people=PEOPLE + "  - {id: cv1, name: \"Trùng\", title: CV, unit: A, scope: none}\n  - {id: cv3, name: \"Chuyên viên 3\", title: CV, unit: A, scope: phong}\n"),
     data_diags=["error DAT01", "error DAT01", "error DAT01", "error DAT01", "error DAT01", "warning DAT06"], scores={"org": 5 / 7},
     data_refs=["DAT01 task:T1:code", "DAT01 task:T5:status", "DAT01 task:T6:due", "DAT06 task:T7:done",
                "DAT01 person:cv1:id", "DAT01 person:cv3:scope"],
     desc="Lỗi trong việc và người của tệp số liệu có ref kind = task / person (§13.1); việc có status sai không được tính (5/7)")

LIB = "package chung\n" + G + "\nparam heSo = 50% in 0%..100%\n" + K.replace("score = value", "score = value * heSo") + "\n"
USELIB = 'org O {\n\tgrading = chung.G\n\tpart p 100% {\n\t\tuse chung.K\n\t}\n}\n'
case("pkg-import-given", None, [], files={"a_chung.kpil": LIB, "b.kpil": 'package t\nimport "chung"\n' + USELIB},
     data=D(T4), data_diags=[], scores={"org": 0.375}, params={"chung.heSo": "50%"},
     desc="Import gói truyền kèm; tệp của gói được import đứng trước vẫn chọn đúng gói chính")
case("pkg-import-given-alias", None, [], files={"a.kpil": 'package t\nimport c "chung"\n' + USELIB.replace("chung.", "c."), "b.kpil": LIB},
     data=D(T4), data_diags=[], scores={"org": 0.75}, params={"c.heSo": "100%"}, desc="Bí danh và tham số của gói truyền kèm")
case("pkg-import-given-missing", P('import "chung"\n' + BASE), ["error PKG01@2:1"], desc="Import gói mà không truyền kèm tệp")
case("pkg-import-given-error", None, ["error REF01@3:46"], files={
    "a.kpil": 'package t\nimport "chung"\norg O {\n\tgrading = chung.KhongCo\n\tpart p 100% { use chung.K }\n}\n',
    "b.kpil": "package chung\n" + K.replace("tasks.count()", "tasks.cout()") + "\n"}, desc="Gói được import có lỗi: chỉ báo lỗi của nó")
case("pkg-import-given-unused-file", None, ["error PKG01@1:9"], files={
    "a.kpil": "package t\n" + BASE + "\n", "b.kpil": "package chung\n"}, desc="Truyền tệp của gói khác mà không import")
case("pkg-import-given-nested", None, ["error PKG01@2:1"], files={
    "a.kpil": 'package t\nimport "chung"\n' + USELIB, "b.kpil": 'package chung\nimport "khac"\n' + G + "\n" + K + "\n"},
     desc="Gói được import không import tiếp gói truyền kèm")
case("pkg-import-self", P('import "t"\n' + BASE), ["error PKG01@2:1"], desc="Gói import chính nó")

# ═══════════════════════════ v4: kind / attr, feed, Host (HOST01), {tham số}, DOC02 (SPEC §17) ═══════════════════════════
MINE = """kpi Mine "Việc của mình" {
	formula = tasks.where(isOwner && done).count() / tasks.where(isOwner).count()
	score = value
}"""
PEOPLE4 = """people:
  - {id: cv1, name: "Chuyên viên 1", title: CV, unit: A, scope: none, kind: can_bo, attrs: {khoi: P1}}
  - {id: cv2, name: "Chuyên viên 2", title: CV, unit: A, scope: none, kind: can_bo, attrs: {khoi: P2}}
  - {id: cs1, name: "Cơ sở 1", title: "", unit: "", scope: none, kind: co_so_gd}
"""
case("v4-selector-kind-attr", P(BASE + "\n" + MINE + """
template A "Khối P1" for kind == "can_bo" && attr("khoi") == "P1" {
	grading = G
	part p 100% {
		use Mine
	}
}
template B "Khối P2" for attr("khoi") == "P2" {
	grading = G
	part p 100% {
		use Mine
	}
}
template C "Cơ sở" for kind == "co_so_gd" {
	grading = G
	part p 100% {
		use K
	}
}
"""), [], data=D(T4, people=PEOPLE4), data_diags=[], scores={"org": 0.75, "cv1": 1.0, "cv2": 0.5, "cs1": 0.75},
     desc="Chọn template theo loại (kind) và thuộc tính (attr) của người, không theo mã người")
case("v4-attr-feed-misuse", P(G + """
kpi K {
	formula = tasks.where(attr("x") == "y").count() / tasks.count()
	score = value
}
kpi K2 {
	formula = feed("giai_ngan")
	score = value
}
org O {
	grading = G
	part p 100% {
		use K
		use K2
	}
}
template T for attr(1) == "P1" {
	grading = G
	part p 100% {
		use K
	}
}
"""), ["error CTX01", "error CTX01", "error TYP02"], desc="attr chỉ trong for của template, nhận chuỗi; feed chỉ làm from của measure")
FEED = """measure kinhPhi "Kinh phí đã giải ngân" VND {
	from = feed("giai_ngan")
}
kpi GN "Giải ngân" {
	formula = kinhPhi / plan(kinhPhi)
	score = min(value, 100%)
}
""" + G + """
org O {
	grading = G
	part p 100% {
		use GN
	}
}"""
case("v4-feed", P(FEED), [], data=D("", """
feeds:
  giai_ngan: {actual: "41 VND", plan: "50 VND"}
"""), data_diags=[], scores={"org": 0.82}, desc="Measure lấy số từ nguồn tự động feed(…) của chương trình nhúng; tên measure tuỳ ý")
case("v4-feed-missing", P(FEED), [], data=D(""), data_diags=["error DAT02"], scores={"org": None},
     data_refs=["DAT02 measure:kinhPhi:actual"], desc="Không có số của feed: thiếu số liệu, ref chỉ tới measure")
case("v4-feed-bad", P("""measure a VND {
	from = feed(1)
}
measure b VND {
	from = feed("GiaiNgan")
}
""" + BASE), ["error TYP02@3:9", "error TYP02@6:9", "warning USE01@2:1", "warning USE01@5:1"], desc="feed nhận một tên viết thường dạng chuỗi")
HOSTED = """measure suCo "Số sự cố" task {
	from = input
	every = month
	agg = sum
	source = "Báo cáo giám sát"
}
measure kinhPhi VND {
	from = feed("giai_ngan")
}
kpi K {
	formula = tasks.where(done && proof).count() / tasks.count()
	score = value
}
kpi K2 {
	formula = suCo / plan(suCo)
	score = value
}
kpi K3 {
	formula = kinhPhi / plan(kinhPhi)
	score = value
}
""" + G + """
org O {
	grading = G
	part p 100% {
		use K
		use K2
		use K3
	}
}
template T for attr("khoi") == "P1" {
	grading = G
	part p 100% {
		use K
	}
}"""
case("v4-host-missing", P(HOSTED), ["error HOST01@12:32", "error HOST01@2:1", "error HOST01@8:1", "error HOST01@36:16"],
     host={"task_fields": ["done"], "periods": False, "feeds": [], "person_attrs": []},
     desc="Chương trình nhúng không gửi proof, periods, feed giai_ngan, thuộc tính khoi: HOST01 ngay khi kiểm tra")
case("v4-host-ok", P(HOSTED), [], host={"task_fields": ["done", "proof"], "periods": True, "feeds": ["giai_ngan"], "person_attrs": ["khoi"]},
     desc="Chương trình nhúng gửi đủ: không chẩn đoán")
case("v4-interp", P("""param muc "Mức trừ" = 25% in 0%..100%
param bat "Bật" = true
kpi K {
	what = "Mỗi lỗi trừ {muc}."
	note = "Tính hệ số: {bat}."
	formula = tasks.where(done && bat).mean(max(0, 1 - muc * errors))
	score = value
}
""" + G + "\n" + ORG), [], params={"muc": "30%", "bat": "false"}, what_has={"K": "Mỗi lỗi trừ 30%. Tính hệ số: không."},
     desc="{tham số} trong what / note được thay bằng giá trị đang dùng, kể cả giá trị truyền từ ngoài")
with open(os.path.join(os.path.dirname(__file__), "..", "packages", "nd335", "nd335.kpil"), encoding="utf-8") as _f:
    ND335_SRC = _f.read()
case("v4-interp-std", None, [], files={"a.kpil": 'package t\nimport "nd335"\n' + """
template T for title == "CV" {
	grading = nd335.XepLoai
	part p 100% {
		use nd335.ChatLuong
	}
}
""", "b_nd335.kpil": ND335_SRC},
     params={"nd335.mucTruMoiLoi": "30%"}, what_has={"nd335.ChatLuong": "trừ 30%"},
     desc="Chữ của gói được import theo tham số truyền vào gói đó")
case("v4-interp-unknown", P("""kpi K {
	what = "Trừ {khongCo} mỗi lỗi"
	formula = tasks.where(done).count() / tasks.count()
	score = value
}
""" + G + "\n" + ORG), ["error REF01@3:9"], desc="{…} phải là tên một tham số")
case("v4-if", P("""param tinh "Tính hệ số" = true
kpi K {
	formula = tasks.where(done).sum(if(tinh, weight, 1)) / tasks.sum(if(tinh, weight, 1))
	score = value
}
kpi K2 {
	formula = tasks.where(done).count() / tasks.count()
	score = if(value > 50%, 100%, value)
}
""" + G + """
org O {
	grading = G
	part p 100% {
		use K
		use K2
	}
}"""), [], params={"tinh": "false"}, data=D("""
  - {code: T1, unit: A, owner: cv1, status: done, due: 2026-03-01, done: 2026-02-20, weight: 3}
  - {code: T2, unit: A, owner: cv1, status: doing, due: 2026-09-01}
"""), data_diags=[], items={"org/p/K": {"value": 50}, "org/p/K2": {"score": 0.5}},
     desc="if(điều kiện, a, b): tham số tắt hệ số thì mỗi việc tính 1 (1/2 = 50%); 50% không lớn hơn 50% nên score = value")
case("v4-if-bad", P("""kpi K {
	formula = tasks.where(done).sum(if(1, weight, 1)) / tasks.count()
	score = value
}
kpi K2 {
	formula = if(true, tasks.count(), 1) / tasks.count()
	score = value
}
""" + G + """
org O {
	grading = G
	part p 100% {
		use K
		use K2
	}
}"""), ["error TYP01@3:37", "error UNI01@7:36"], desc="if: điều kiện đúng/sai; hai nhánh cùng đơn vị")
case("v4-doc02", P("""param muc = 25% in 0%..100%
kpi K {
	what = "Mỗi lỗi trừ 25%."
	note = "Đạt 90% là tốt."
	formula = tasks.where(done).mean(max(0, 1 - muc * errors))
	score = value
}
""" + G + "\n" + ORG), ["warning DOC02@4:9"], desc="what ghi cứng giá trị mặc định của tham số KPI dùng: cảnh báo, gợi ý viết {muc}")

# ═══════════════════════════ v5 (§18) ═══════════════════════════
V5_TPL = """template T "Trường" for kind == "co_so_gd" {
	grading = G
	subject = truong
	part p 100% {
		use K
	}
}"""
case("v5-subject", P("""param muc = 80% in 0%..100%
subject cuc "Cục"
subject truong "Trường" {
	what = "Đạt {muc} là tốt."
	kind = "co_so_gd"
	map = "vietnam"
}
kpi K {
	formula = tasks.where(done).count() / tasks.count()
	score = min(value / muc, 1)
}
""" + G + """
org O {
	grading = G
	subject = cuc
	part p 100% {
		use K
	}
}
""" + V5_TPL), [], desc="subject: loại đối tượng của org và template; {tham số} trong what")
case("v5-subject-bad", P("""subject truong "Trường" {
	kind = "Cơ sở"
	map = 5
	mau = "đỏ"
}
subject thua "Thừa"
""" + K + "\n" + G + """
org O {
	grading = G
	subject = G
	part p 100% {
		use K
	}
}
""" + V5_TPL), ["error TYP02@3:9", "error TYP02@4:8", "error SYN04@5:2", "error REF01@19:12", "warning USE01@7:1"],
     desc="kind/map sai dạng; thuộc tính lạ; subject = tên không phải subject; subject không dùng")
case("v5-unit-title", P("""unit tyDong "tỷ đồng" = 1000000000 VND, ho "hộ"
measure m "Đã chi" tyDong {
	from = input
	every = quarter
	source = "VP"
}
measure n "Hộ" ho {
	from = input
	every = quarter
	source = "VP"
}
kpi K {
	formula = m / plan(m)
	score = value
}
kpi K2 {
	formula = n / plan(n)
	score = value
}
""" + G + """
org O {
	grading = G
	part p 100% {
		use K
		use K2
	}
}"""), [], desc="unit có tên đọc, không đổi cách tính",
     data="kpil_data: 3\nperiod: {from: 2026-01-01, to: 2026-12-31}\npeople: []\ntasks: []\nmeasures:\n  m: {actual: 2, plan: 4000000000 VND}\n  n: {actual: 3, plan: 4}\n",
     data_diags=[], scores={"org": 0.625})
V5_TASKS = """people: []
tasks:
  - {code: A, type: trong_tam, group: A, unit: U, status: done, due: 2026-05-01, done: 2026-04-01}
  - {code: B, type: trong_tam, group: A, unit: U, status: doing, due: 2027-03-01}
  - {code: C, type: trong_tam, group: A, unit: U, status: done, due: 2025-05-01, done: 2025-04-01}
"""
case("v5-tasks-chosen", P(BASE), [], desc="tasks_chosen: mọi việc trong tệp thuộc kỳ (2/3 xong)",
     data="kpil_data: 3\ntasks_chosen: true\nperiod: {from: 2026-01-01, to: 2026-12-31}\n" + V5_TASKS, data_diags=[], items={"org/p/K": {"value": 200/3}})
case("v5-tasks-not-chosen", P(BASE), [], desc="Không có tasks_chosen: lọc theo §11.3 (chỉ còn việc A)",
     data="kpil_data: 3\nperiod: {from: 2026-01-01, to: 2026-12-31}\n" + V5_TASKS, data_diags=[], items={"org/p/K": {"value": 100}})

# ═══════════════════════════ v6 (§19): tua số liệu ═══════════════════════════
V6_HEAD = "kpil_data: 3\nperiod: {from: 2026-01-01, to: 2026-12-31}\nunit_names: {U: \"Phòng U\"}\npeople: []\n"
V6_TASKS = V6_HEAD + """tasks:
  - {code: T1, unit: U, status: done, due: 2026-03-01, done: 2026-02-20, proof: true}
  - {code: T2, unit: U, status: done, due: 2026-05-31, done: 2026-08-10, errors: 1, proof: true}
  - {code: T3, unit: U, status: done, created: 2026-09-01, due: 2026-09-30, done: 2026-09-10}
  - {code: T4, unit: U, status: doing, due: 2026-12-31}
"""
V6_KPI = P("""kpi K "Xong trên việc đến hạn" {
	formula = tasks.where(done).count() / tasks.where(done || overdue).count()
	score = value
}
kpi K2 "Số việc" {
	formula = tasks.count()
	score = min(value / (4 task), 1)
}
kpi K3 "Có minh chứng" {
	formula = tasks.where(proof).count()
	score = min(value / (2 task), 1)
}
""" + G + """
org O {
	grading = G
	part p 100% {
		use K
		use K2
		use K3
	}
}""")
case("v6-at-tasks", V6_KPI, [], at="2026-06-30", data=V6_TASKS, data_diags=[],
     items={"org/p/K": {"value": 50}, "org/p/K2": {"value": 3}, "org/p/K3": {"value": 1}},
     desc="Tua tới 30/6: T2 xong tháng 8 thành đang làm và quá hạn, T3 tạo tháng 9 chưa có")
case("v6-at-done-day", V6_KPI, [], at="2026-08-10", data=V6_TASKS, data_diags=[],
     items={"org/p/K": {"value": 100}, "org/p/K2": {"value": 3}, "org/p/K3": {"value": 2}},
     desc="Đúng ngày xong thì việc đã xong (tính tới cuối ngày)")
case("v6-at-end", V6_KPI, [], at="2026-12-31", data=V6_TASKS, data_diags=[],
     items={"org/p/K": {"value": 100}, "org/p/K2": {"value": 4}, "org/p/K3": {"value": 2}},
     desc="Tua tới ngày cuối kỳ: như không tua")
def V6_M(agg):
    return P(f"""unit su
measure suCo "Sự cố" su {{
	from = input
	every = month
	agg = {agg}
	source = "Báo cáo"
}}
kpi K {{
	formula = suCo
	score = min(value / (10 su), 1)
}}
""" + G + "\n" + ORG)
case("v6-at-periods", V6_M("sum"), [], at="2026-03-30", data=V6_HEAD + """measures:
  suCo:
    periods:
      - {period: 2026-01, actual: 2}
      - {period: 2026-02, actual: 3}
      - {period: 2026-03, actual: 4}
""", data_diags=[], items={"org/p/K": {"value": 5}}, desc="Tháng 3 chưa hết ngày 30/3 nên chưa tính")
case("v6-at-labels", V6_M("sum"), [], at="2026-03-31", data=V6_HEAD + """measures:
  suCo:
    periods:
      - {period: 2026-Q1, actual: 1}
      - {period: 2026-03, actual: 2}
      - {period: 2026-W13, actual: 4}
      - {period: 2026-W14, actual: 8}
      - {period: 2026-03-31, actual: 16}
      - {period: 2026-04-01, actual: 32}
      - {period: "2026", actual: 64}
      - {period: "Đợt 1", actual: 128}
""", data_diags=["warning DAT07"], data_refs=["DAT07 measure:suCo"], items={"org/p/K": {"value": 151}},
     desc="Nhãn quý, tháng, tuần ISO, ngày, năm; nhãn không đọc được thì giữ nguyên (1+2+4+16+128)")
case("v6-at-nothing-yet", V6_M("last"), [], at="2026-01-15", data=V6_HEAD + """measures:
  suCo:
    periods:
      - {period: 2026-01, actual: 2}
""", data_diags=["error DAT02"], data_refs=["DAT02 measure:suCo:actual"], scores={"org": None}, desc="Chưa kỳ nào kết thúc: chưa có số")
case("v6-at-nothing-yet-evidence", V6_M("last").replace('source = "Báo cáo"', 'source = "Báo cáo"\n\tevidence = required'), [], at="2026-01-15", data=V6_HEAD + """measures:
  suCo:
    periods:
      - {period: 2026-01, actual: 2, evidence: "x"}
""", data_diags=["error DAT02"], data_refs=["DAT02 measure:suCo:actual"], scores={"org": None}, desc="Chưa có số thì báo thiếu số, không báo thiếu minh chứng")
case("v6-at-no-periods", V6_M("last"), [], at="2026-01-15", data=V6_HEAD + "measures:\n  suCo: 5\n",
     data_diags=["warning DAT07"], data_refs=["DAT07 measure:suCo"], items={"org/p/K": {"value": 5}}, desc="Số không ghi theo kỳ: giữ nguyên, cảnh báo")

def main():
    for d in glob.glob(os.path.join(ROOT, "[0-9]*")):
        shutil.rmtree(d)
    os.makedirs(ROOT, exist_ok=True)
    names = set()
    for i, c in enumerate(cases, 1):
        assert c["name"] not in names, c["name"]
        names.add(c["name"])
        d = os.path.join(ROOT, f"{i:03d}-{c['name']}")
        os.makedirs(d)
        files = c["files"] or {"input.kpil": c["src"]}
        for fn, src in files.items():
            with open(os.path.join(d, fn), "w", encoding="utf-8", newline="\n") as f:
                f.write(src)
        if c["data"] is not None:
            with open(os.path.join(d, "data.yaml"), "w", encoding="utf-8", newline="\n") as f:
                f.write(c["data"])
        exp = {}
        if c["desc"]:
            exp["desc"] = c["desc"]
        if c["params"]:
            exp["params"] = c["params"]
        if c["host"] is not None:
            exp["host"] = c["host"]
        if c["at"]:
            exp["at"] = c["at"]
        exp["diags"] = c["diags"]
        for k in ("data_diags", "data_refs", "scores", "grades", "items", "parts", "what_has"):
            if c[k] is not None:
                exp[k] = c[k]
        with open(os.path.join(d, "expect.yaml"), "w", encoding="utf-8", newline="\n") as f:
            yaml.safe_dump(exp, f, allow_unicode=True, sort_keys=False, width=200)
    print(f"đã sinh {len(cases)} ca vào {os.path.normpath(ROOT)}")

if __name__ == "__main__":
    main()
