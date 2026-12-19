# Đặc tả ngôn ngữ KPIL — phiên bản 6

> **Mới ở phiên bản 6** (19/12/2026), §19: tua số liệu về một ngày trong kỳ rồi chấm (`Data.At`, cờ
> `--at`), luật `DAT07`; tệp `demo.yaml` đi theo bộ KPI; việc có `created`, số liệu có `unit_names`.
> Cú pháp `.kpil` không đổi. Bộ KPI và số liệu cũ vẫn chạy như cũ.

> **Mới ở phiên bản 5** (19/12/2026), §18: loại đối tượng được chấm `subject` (tên, mô tả, bản đồ) để
> chương trình nhúng trình bày theo từng loại; tên đọc của đơn vị `unit tyDong "tỷ đồng" = …`; số liệu
> có `tasks_chosen` khi chương trình nhúng đã tự chọn việc của kỳ. Bộ KPI và số liệu cũ vẫn chạy như cũ.

> **Mới ở phiên bản 4** (18/12/2026), §17: hợp đồng với chương trình nhúng (`Host`, `HOST01`); chữ mô
> tả theo tham số `{ten}` trong `what` / `note` (`DOC02`); nguồn số liệu tự động `from = feed("…")`;
> loại và thuộc tính của người (`kind`, `attr("…")`) trong điều kiện `for`; hàm `if(c, a, b)`; tham số
> `nd335.tinhHeSo`. Bộ KPI và số liệu viết cho phiên bản 2, 3 vẫn đọc và chấm như cũ.

> **Mới ở phiên bản 3** (13/12/2026): văn bản căn cứ `doc` và mô tả cho người đọc `what` / `basis` /
> `note` trên kpi, measure, part, param (§6.10), luật `DOC01` (policy `require_basis`); chỉ báo theo
> dõi `watch` (§6.7); tham số có/không `true | false` (§6.1); trường `proof` của việc (§7.5); gộp số
> nhiều kỳ `agg` + `periods` (§6.5, §11); IR v3 có `docs`, `formula_words`, `what`, `basis`, `watch`
> (§12); báo cáo có `terms`, `threshold`, `watch` (§12.1); việc xong thiếu ngày xong là cảnh báo
> `DAT06` (trước là `DAT01`); chẩn đoán số liệu và ghi chú khi chấm có `ref` chỉ ra thiếu cái gì,
> kèm tiêu đề, kể cả lỗi trong việc và người của tệp số liệu (§13.1). Bộ KPI và số liệu viết cho phiên bản 2 vẫn đọc và chấm như cũ.

KPIL (*KPI Language*) là ngôn ngữ để **viết ra** một bộ chỉ tiêu (KPI) cùng **cách tính điểm**, rồi
cho máy **kiểm chứng** bộ chỉ tiêu ấy có nhất quán không, giống tinh thần Lean: viết đặc tả trước,
trình kiểm tra chứng minh các tính chất, sai ở đâu báo đúng dòng đúng cột.

Cú pháp giống Go: có `package`, `import`, khối `{ … }`, xuống dòng là hết câu, chú thích `//`.
Tài liệu này là **nguồn chuẩn duy nhất**: bản cài đặt bằng Go (thư mục gốc repo) và mọi bản cài
đặt khác (Rust trong dashboard…) phải làm đúng như ở đây và chạy qua bộ kiểm thử tuân thủ
`tests/conformance/`. Chỗ nào tài liệu và mã Go khác nhau thì đó là lỗi, cần sửa một trong hai.

Quy ước trong tài liệu: `phải` = bắt buộc, vi phạm là lỗi; `nên` = khuyến nghị.
Ví dụ ✅ là viết đúng, ❌ là viết sai kèm mã lỗi trình kiểm tra trả về.

---

## Mục lục

1. [Một chương trình đầu tiên](#1-một-chương-trình-đầu-tiên)
2. [Tệp, gói và import](#2-tệp-gói-và-import)
3. [Từ vựng](#3-từ-vựng)
4. [Ngữ pháp (EBNF)](#4-ngữ-pháp-ebnf)
5. [Đơn vị đo](#5-đơn-vị-đo)
6. [Các khai báo](#6-các-khai-báo)
7. [Biểu thức, kiểu và ngữ cảnh](#7-biểu-thức-kiểu-và-ngữ-cảnh)
8. [Ngữ nghĩa chấm điểm](#8-ngữ-nghĩa-chấm-điểm)
9. [Tham số và truyền tham số từ ngoài](#9-tham-số-và-truyền-tham-số-từ-ngoài)
10. [Policy](#10-policy)
11. [Tệp số liệu (YAML)](#11-tệp-số-liệu-yaml)
12. [Dạng trung gian IR](#12-dạng-trung-gian-ir)
13. [Chẩn đoán (mã lỗi)](#13-chẩn-đoán-mã-lỗi)
14. [Gói nd335](#14-gói-nd335)
15. [Kiểm thử tuân thủ cho bản cài đặt khác](#15-kiểm-thử-tuân-thủ-cho-bản-cài-đặt-khác)
16. [Sổ tay viết KPIL (cho người và LLM)](#16-sổ-tay-viết-kpil-cho-người-và-llm)
17. [Phiên bản 4: hợp đồng với chương trình nhúng](#17-phiên-bản-4-hợp-đồng-với-chương-trình-nhúng)
18. [Phiên bản 5: loại đối tượng, tên đơn vị, việc đã chọn](#18-phiên-bản-5-loại-đối-tượng-tên-đơn-vị-việc-đã-chọn)
19. [Phiên bản 6: tua số liệu, data demo](#19-phiên-bản-6-tua-số-liệu-data-demo)

---

## 1. Một chương trình đầu tiên

```kpil
package vd

import "nd335"

param tuDanhGia "Tỷ lệ tự đánh giá" = 30% in 0%..50%

kpi XongDungHan "Việc xong đúng hạn" {
	formula = tasks.where(done && onTime).count() / tasks.where(!cancelled).count()
	direction = up
	scale = nd335.Muc5
	levels = [60%, 75%, 85%, 95%]
}

org Cuc "Kết quả của Cục" {
	grading = nd335.XepLoai
	part chung "Tiêu chí chung" 30% {
		review = { self: tuDanhGia, superior: 100% - tuDanhGia }
	}
	part ketQua "Kết quả" 70% {
		use XongDungHan
	}
}

template ChuyenVien "Công chức chuyên môn" for title in ["CV", "CVC", "CVCC"] {
	grading = nd335.XepLoai
	part chung "Tiêu chí chung" 30% {
		review = { self: tuDanhGia, manager: 100% - tuDanhGia }
	}
	part ketQua "Kết quả" 70% {
		score = mean(SoLuong, ChatLuong, TienDo)
		use nd335.SoLuong
		use nd335.ChatLuong
		use nd335.TienDo
	}
}
```

```
kpil check vd.kpil                                   # kiểm tra
kpil score vd.kpil --data so_lieu.yaml               # chấm điểm một kỳ
kpil score vd.kpil --data so_lieu.yaml --param tuDanhGia=40%   # đổi 30/70 thành 40/60
kpil ir vd.kpil --json                               # dạng trung gian cho chương trình khác
kpil explain vd.kpil --data so_lieu.yaml --kpi ViecDungHan           # các việc KPI tính (tổ chức)
kpil explain vd.kpil --data so_lieu.yaml --kpi nd335.SoLuong --person cv-01 --json
```

`kpil explain` (thư viện: `Explain` / `explain`) liệt kê **các tập việc** mà công thức một KPI dùng
khi chấm tổ chức (`org`, mặc định) hoặc một người: mỗi `tasks.where(…)` trong công thức, kể cả trong
các measure tính từ việc, với mã các việc trong tập, theo thứ tự công thức dùng tới; `tasks` là mọi
việc của kỳ. Dùng đúng bộ tính của `score` (cùng kỳ §11.3, cùng định nghĩa trường việc §7.5), nên số
việc khớp với giá trị KPI. KPI viết `bídanh.Tên` cho gói chuẩn. Công thức không tính được thì
`note` ghi lý do. KPI hoặc người không có: lỗi, mã thoát 1. JSON:
`{"kpi", "subject", "sets": [{"expr", "tasks": [mã việc…]}], "note"?}`.

Ý nghĩa: tổ chức (`org`) được chấm 30% bằng đánh giá tay (tự đánh giá + cấp trên), 70% bằng KPI tính
tự động từ việc trên dashboard. Mỗi công chức khớp điều kiện `for` được chấm theo khuôn (`template`)
`ChuyenVien`; không ghi tên ai trong tệp KPIL — người lấy từ dữ liệu.

---

## 2. Tệp, gói và import

- Tệp nguồn là văn bản **UTF-8**, đuôi `.kpil`.
- Dòng đầu tiên có nghĩa (bỏ qua chú thích, dòng trống) **phải** là `package <tên>`.
- Một **gói** là một hay nhiều tệp cùng tên package, kiểm tra chung như một tệp
  (`kpil check a.kpil b.kpil c.kpil`).
- `import` đứng ngay sau `package`, trước mọi khai báo. `import "ten"` lấy gói `ten` từ **các tệp
  truyền cùng lúc**: `kpil check cuc.kpil packages/nd335/nd335.kpil`. Có thể đặt bí danh:
  `import n "nd335"`; mặc định bí danh là tên gói.
- **Gói chính** (gói được kiểm tra, chấm điểm) là gói đầu tiên, theo thứ tự tệp, không bị gói khác
  import. Tệp không thuộc gói chính, cũng không thuộc gói mà gói chính import, là lỗi `PKG01`.
- Gói được import không import tiếp gói truyền kèm khác. Gói được import có lỗi thì **chỉ** báo lỗi
  của nó, chưa kiểm tra gói chính; cảnh báo của nó không hiện khi kiểm tra gói chính.
- `import "kpil/ten"` là **kiểu cũ**: lấy bản nhúng sẵn trong chương trình (§14), không cần truyền
  tệp. Còn chạy để các bộ KPI cũ không hỏng, sẽ bỏ; bộ mới dùng `import "ten"`.
- Dùng thành phần của gói đã import bằng `gói.Tên`: `nd335.XepLoai`, `use nd335.SoLuong`.
- Mỗi lần import là một bản riêng của gói, nên tham số truyền cho gói (§9) không lẫn giữa các lần chạy.

**Thứ tự khai báo không quan trọng**: có thể dùng một tên trước khi khai báo nó.

---

## 3. Từ vựng

### 3.1 Khoảng trắng và chú thích

Dấu cách, tab, `\r` bị bỏ qua. Xuống dòng (`\n`) có ý nghĩa (§3.7).
Chú thích `// đến hết dòng` và `/* nhiều dòng */` (không lồng nhau).

### 3.2 Tên (identifier)

```
tên = chữ { chữ | chữ_số }       chữ = chữ cái Unicode (kể cả tiếng Việt có dấu) | "_"
```
Phân biệt hoa thường. ✅ `tyLeXong`, `doanhThu_2026`, `tỷLệ` (được, nhưng **nên** dùng không dấu).

### 3.3 Từ khóa

- **Từ khóa cứng** (không bao giờ làm tên): `package import for in true false`.
- **Từ khóa mềm**: `unit param measure kpi scale grading org template part use policy doc subject`.
  Ở **đầu một dòng** (cấp tệp hoặc trong khối), một từ khóa mềm là từ khóa **trừ khi** ngay sau nó
  là `=` hoặc `:`; khi đó nó là tên thuộc tính. Ở mọi chỗ khác nó là tên bình thường.
  ```kpil
  kpi K {
  	unit = VND/employee          // "unit" ở đây là thuộc tính vì theo sau là '='
  	formula = tasks.where(unit == "QL").count() / tasks.count()   // "unit" là trường của việc
  }
  ```
- **Từ ngữ cảnh** (chỉ có nghĩa ở vị trí cụ thể, còn lại là tên): `weight` (sau `use`, sau tên kpi
  trong part), `level` `limit` `of` `target` (trong `scale`/`grading`).

### 3.4 Số và phần trăm

```
số       = chữ_số { chữ_số | "_" chữ_số } [ "." chữ_số {…} ] [ ("e"|"E") ["+"|"-"] chữ_số {…} ]
           | "." chữ_số {…}
phần_trăm = số "%"                  (không có dấu cách giữa số và %)
```
✅ `12` `1.5` `1_000_000` `1e9` `2.5e-3` `30%` `0.5%`
❌ `1__0` `1_` (dấu `_` phải đứng giữa hai chữ số) · `1e` (thiếu số mũ) · `5km` → `SYN01`, phải
viết `5 km` (số và đơn vị cách nhau một dấu cách).

`30%` có giá trị **0,30** — mọi tỷ lệ và mọi điểm trong KPIL là phân số, `100%` = 1.

### 3.5 Chuỗi

Trong dấu nháy kép thẳng `"…"`, trên **một dòng**. Thoát được: `\n` `\t` `\\` `\"`.
❌ Dấu nháy cong `“…”` → `SYN01` (bộ tách từ vẫn đọc tiếp như chuỗi để không báo lỗi dây chuyền).
❌ Ký tự điều khiển trong chuỗi, `\x`, `\u` → `SYN01`.

### 3.6 Toán tử và dấu

```
+  -  *  /  !  &&  ||  ==  !=  <  <=  >  >=  =  :  ,  ;  .  ..  ^  (  )  [  ]  {  }
```
❌ `&` `|` đơn lẻ (phải là `&&` `||`), `×` `÷` (phải là `*` `/`), `%` đứng một mình → `SYN01`.

### 3.7 Tự chèn dấu chấm phẩy (giống Go)

Câu kết thúc ở cuối dòng. Cụ thể: khi gặp xuống dòng (hoặc hết tệp, hoặc chú thích `/* */` có xuống
dòng), nếu từ tố cuối cùng trên dòng là **tên, số, phần trăm, chuỗi, `true`, `false`, `)`, `]`, `}`**
thì một dấu `;` được tự chèn. Hệ quả:

- Muốn viết một biểu thức trên nhiều dòng thì **để toán tử ở cuối dòng**:
  ```kpil
  formula = tasks.where(done).count() /
  	tasks.count()                // ✅
  ```
  ```kpil
  formula = tasks.where(done).count()
  	/ tasks.count()              // ❌ SYN02: dòng đầu đã kết thúc câu
  ```
- Trong `( … )`, `[ … ]`, `{ … }` của danh sách, đối số, map: xuống dòng tự do, **dấu phẩy ở cuối
  mỗi dòng**, dấu phẩy cuối cùng được phép:
  ```kpil
  levels = [
  	50%,
  	70%,          // ✅ dấu phẩy cuối được phép
  ]
  ```
  Quên dấu phẩy khi xuống dòng là `SYN02` báo **đúng chỗ cần thêm dấu phẩy**.
- Có thể viết nhiều câu trên một dòng bằng `;` tường minh: `from = input; every = month`.

---

## 4. Ngữ pháp (EBNF)

Ký hiệu: `[x]` tùy chọn, `{x}` lặp 0+ lần, `|` hoặc, `"…"` từ tố. `;` là dấu chấm phẩy
(thường do xuống dòng tự chèn). `title` là một chuỗi tiêu đề tùy chọn.

```ebnf
File        = PackageClause ";" { ImportDecl ";" } { TopDecl ";" } .
PackageClause = "package" ident .
ImportDecl  = "import" [ ident ] string .

TopDecl     = UnitDecl | ParamDecl | PolicyDecl | ScaleDecl | GradingDecl
            | MeasureDecl | KpiDecl | OrgDecl | TemplateDecl | DocDecl | SubjectDecl .

UnitDecl    = "unit" UnitItem { "," UnitItem } .
UnitItem    = ident [ title ] [ "=" Expr ] .             (* có "=" là bí danh; title: tên đọc, v5 *)

ParamDecl   = "param" ident [ title ] "=" AddExpr [ "in" AddExpr ".." AddExpr ] [ Block ] .   (* Block: what, basis, note *)

PolicyDecl  = "policy" Block .
ScaleDecl   = "scale" ident [ title ] Block .            (* level …, step = … *)
GradingDecl = "grading" ident [ title ] Block .          (* "Loại" >= x%, limit … *)
MeasureDecl = "measure" ident [ title ] UnitExpr Block .
KpiDecl     = "kpi" ident [ title ] [ "weight" AddExpr ] Block .   (* weight chỉ khi nằm trong part *)
OrgDecl     = "org" ident [ title ] Block .
TemplateDecl= "template" ident [ title ] "for" Expr Block .
PartDecl    = "part" ident [ title ] AddExpr Block .     (* chỉ trong org/template *)
DocDecl     = "doc" ident [ title ] [ Block ] .          (* văn bản căn cứ; thân tùy chọn *)
SubjectDecl = "subject" ident [ title ] [ Block ] .      (* loại đối tượng, §18.1; thân tùy chọn *)

Block       = "{" { Item ";" } "}" .
Item        = Setting | UseStmt | LevelStmt | GradeStmt | LimitStmt | KpiDecl | PartDecl .
Setting     = ident "=" Expr .
UseStmt     = "use" QualIdent [ "weight" AddExpr ] .
LevelStmt   = "level" string AddExpr ".." AddExpr [ "target" ] .
GradeStmt   = string ( ">=" | "<" ) AddExpr .           (* ">" "<=" bị trình kiểm tra từ chối *)
LimitStmt   = "limit" string "<=" AddExpr "of" string .
QualIdent   = ident [ "." ident ] .

Expr        = OrExpr .
OrExpr      = AndExpr { "||" AndExpr } .
AndExpr     = CmpExpr { "&&" CmpExpr } .
CmpExpr     = AddExpr [ ( "==" | "!=" | "<" | "<=" | ">" | ">=" | "in" ) AddExpr ] .   (* không xâu chuỗi *)
AddExpr     = MulExpr { ( "+" | "-" ) MulExpr } .
MulExpr     = Unary { ( "*" | "/" ) Unary } .
Unary       = ( "-" | "!" ) Unary | Postfix .
Postfix     = Primary { "." ident | "(" [ ExprList ] ")" } .
Primary     = ident | Quantity | string | "true" | "false"
            | "(" Expr ")" | "[" [ ExprList ] "]" | MapLit .
Quantity    = number [ UnitSuffix ] | percent .
UnitSuffix  = ident | "(" UnitExpr ")" .                 (* chỉ khi ở cùng dòng ngay sau số *)
ExprList    = Expr { "," Expr } [ "," ] .
MapLit      = "{" [ ident ":" Expr { "," ident ":" Expr } [ "," ] ] "}" .

UnitExpr    = "(" UnitExpr ")" | UnitAtom { ( "*" | "/" ) UnitAtom } .
UnitAtom    = ( ident | "1" ) [ "^" [ "-" ] number ] .
```

Độ ưu tiên (cao → thấp): hậu tố `.x` `f()` → một ngôi `-` `!` → `*` `/` → `+` `-` →
so sánh và `in` → `&&` → `||`. Phép hai ngôi kết hợp trái. **So sánh không xâu chuỗi**:
`a < b < c` là `SYN02`; viết `a < b && b < c`.

`a.b` khi `a` là tên gói đã import là tham chiếu `gói.Tên`; khi `a` là tập việc là gọi phương thức.

**Lỗi cú pháp chặn kiểm tra ngữ nghĩa**: nếu còn lỗi `SYN01`/`SYN02`, trình kiểm tra chỉ báo các
lỗi đó (như trình biên dịch Go) để tránh lỗi dây chuyền. Sửa hết lỗi cú pháp rồi kiểm tra lại.

---

## 5. Đơn vị đo

Mỗi con số trong KPIL mang **thứ nguyên** (tiền VND, thời gian, việc, lượt…) và **hệ số** so với
đơn vị gốc. Trình kiểm tra suy ra đơn vị của mọi công thức và từ chối phép tính vô nghĩa
(cộng tiền với giờ, so sánh số ngày với số trơn…).

### 5.1 Đơn vị có sẵn

| Thứ nguyên | Đơn vị (hệ số so với gốc) |
|---|---|
| không thứ nguyên | `1` `x` (1) · `%` (0,01) · `bp` (0,0001) |
| thời gian | `second` `s` (1) · `minute` `min` (60) · `hour` `h` (3600) · `day` (86400) · `week` (604800) |
| độ dài | `m` (1) · `km` (1000) · `mile` (1609,344) |
| diện tích | `m2` (1) · `ha` (10000) |
| thể tích | `m3` (1) · `l` (0,001) |
| khối lượng | `g` (0,001) · `kg` (1) · `t` (1000) |
| năng lượng | `kWh` (1) · `MWh` (1000) |
| tiền | `VND` · `USD` · `EUR` — **ba thứ nguyên khác nhau**, không tự quy đổi |
| đếm | `point` · `task` (số việc; `tasks.count()` có đơn vị `task`) |

### 5.2 Khai báo đơn vị

```kpil
unit vong, truong, employee            // đơn vị đếm mới, mỗi cái một thứ nguyên riêng
unit trieuDong = 1000000 VND           // bí danh: cùng thứ nguyên VND, hệ số 1 000 000
unit nghinKhach = 1000 customer        // bí danh của đơn vị tự khai báo
```
Khai báo lại đơn vị có sẵn, hay khai báo trùng, là `REF02`. Đơn vị chưa khai báo là `SYN03`
(kèm gợi ý tên gần đúng).

### 5.3 Biểu thức đơn vị và đại lượng

Đơn vị ghép bằng `*`, `/`, `^`: `VND/employee`, `kWh/m2`, `m^2`, `1/day`. Khi đứng sau con số mà
ghép nhiều thành phần thì **phải** đặt trong ngoặc: `80000 (VND/employee)`, `5 (km/hour)`.
Một thành phần thì không cần: `48 hour`, `1.2e9 VND`, `100 trieuDong`.

### 5.4 Quy tắc tính

- `+ - == != < <= > >=`: hai vế **phải cùng thứ nguyên** (khác hệ số được: `2 day > 36 hour` đúng). Sai → `UNI01`.
- `* /`: thứ nguyên nhân/chia: `doanhThu / nhanSu` có đơn vị `VND/employee`.
- Tỷ lệ cùng thứ nguyên chia nhau thành **không thứ nguyên**, hiển thị là `%`.
- Mọi giá trị được tính ở **đơn vị gốc** (giây, VND, kg…), chỉ đổi sang đơn vị hiển thị khi in.

### 5.5 Số trơn (số không ghi đơn vị)

Ở **vị trí có đơn vị mong đợi** — ngưỡng `levels`, `target`, giá trị mặc định/khoảng của `param`,
giá trị truyền cho `param` — số trơn **nhận đơn vị mong đợi**:
```kpil
kpi ThoiGianXuLy { … unit = hour; levels = [72, 48, 24, 8] }   // ✅ nghĩa là 72 hour, 48 hour…
```
**Ngoại lệ**: khi đơn vị mong đợi là `%` (hoặc bất cứ đơn vị không thứ nguyên có hệ số ≠ 1) thì số
trơn **mơ hồ** (`50` là 50% hay 5000%?) → `UNI04`. Viết `50%`.

Những chỗ **chỉ nhận %** (số trơn là `UNI04`): ngưỡng xếp loại, khoảng `level`, `step`, tỷ lệ
`limit`, trọng số `part`, tỷ lệ trong `review`, `qualitative_max`.

**Trong công thức** (formula, score, where…) số trơn là **không thứ nguyên**, không tự mang đơn vị:
`daysLate > 3` là `UNI01` → viết `daysLate > 3 day`.

---

## 6. Các khai báo

Tên ở cấp tệp dùng **chung một không gian tên** (param, measure, kpi, scale, grading, org, template,
tên gói import). Trùng tên là `REF02`. Tên dành riêng (không đặt được): `tasks input value target
plan prev abs min max mean clamp coalesce tag org`.

Thuộc tính lạ trong một khối là `SYN04`; khai báo một thuộc tính hai lần là `SYN05`.

### 6.1 `param` — tham số

```kpil
param tuDanhGia "Tỷ lệ tự đánh giá" = 30% in 0%..50%
param hanXuLy = 48 hour in 1 hour..30 day
param heSo = 2
param canNgayXong "Cần ngày xong để tính đúng hạn" = false      // có/không (v3)
param mucTieu "Mục tiêu giải ngân" = 95% in 50%..100% {          // kèm mô tả (v3, §6.10)
	what = "Tỷ lệ giải ngân phải đạt đến 31/12"
	basis = [KH2027("Điều 2 khoản 3")]
}
```
- Giá trị mặc định là **biểu thức hằng** (số, %, đại lượng, tham số khác, `+ - * /`). `TYP03` nếu không hằng.
- `in lo..hi` (tùy chọn): khoảng hợp lệ, cùng đơn vị với mặc định (`UNI03`), `lo ≤ hi` và mặc định
  nằm trong khoảng (`PAR02`).
- Đơn vị của tham số là đơn vị của giá trị mặc định.
- Dùng được ở mọi biểu thức: công thức, ngưỡng, trọng số part, tỷ lệ review, score.
- Giá trị có thể đổi từ ngoài mà **không sửa tệp** — xem §9.
- **Tham số có/không** (v3): giá trị mặc định là `true` hoặc `false`. Có kiểu đúng/sai, dùng được
  trong điều kiện (`tasks.where(done && (onTime || !canNgayXong))`), **không** dùng làm số (`TYP01`),
  **không** có khoảng `in` (`PAR02`). Truyền từ ngoài bằng `"true"` / `"false"` (giá trị khác: `PAR02`).
- Thân `{ … }` tùy chọn chỉ nhận `what`, `basis`, `note` (§6.10).

### 6.2 `policy` — chính sách kiểm tra

Tối đa một khối mỗi gói. Xem §10.

### 6.3 `scale` — thang mức điểm

```kpil
scale Muc5 {
	level "Không hoàn thành"     0%..65%
	level "Cần cải thiện"       70%..80%
	level "Hoàn thành"          85%..95%
	level "Hoàn thành tốt"     100%..110% target
	level "Hoàn thành xuất sắc" 115%..120%
	step = 5%
}
```
- Mỗi `level "Tên" lo..hi` là **khoảng điểm** của mức đó; liệt kê từ thấp lên cao.
- `step` (mặc định 5%): bước điểm; điểm được làm tròn **xuống** theo step.
- Ràng buộc (`SCL01`): ít nhất 2 level; `lo ≤ hi`; `lo`, `hi` là bội số của step; level sau bắt đầu
  **đúng một step** sau level trước (không chồng, không hở); tối đa một `target`.
- Level "đạt mục tiêu": level có `target`; nếu không có thì level có khoảng chứa 100%; không xác
  định được → `SCL01`.

### 6.4 `grading` — bảng xếp loại

```kpil
grading XepLoai {
	"Hoàn thành xuất sắc nhiệm vụ" >= 90%
	"Hoàn thành tốt nhiệm vụ"      >= 70%
	"Hoàn thành nhiệm vụ"          >= 50%
	"Không hoàn thành nhiệm vụ"    <  50%
	limit "Hoàn thành xuất sắc nhiệm vụ" <= 20% of "Hoàn thành tốt nhiệm vụ"
}
```
- Dòng `"Loại" >= x%`: loại này từ x% trở lên (tới cận dưới của loại cao hơn).
- Đúng **một** dòng `"Loại" < x%` cho loại thấp nhất, và x phải bằng cận dưới thấp nhất của các dòng `>=`.
- Chỉ dùng `>=` và `<` (`SCL02` cho `>`, `<=`). Hai loại cùng cận dưới, hở, hay không phủ hết
  trục điểm → `SCL02`.
- `limit "A" <= r of "B"`: số người loại A không quá r × số người loại B (trong cùng một grading,
  trên toàn bộ người được chấm). Vi phạm là cảnh báo `QTA01` lúc chấm; **không tự hạ loại** — cấp
  có thẩm quyền chọn người.

### 6.5 `measure` — đại lượng đo

```kpil
measure vanBanXong "Văn bản đã hoàn thành" task {
	from = tasks.where(group == "A" && done).count()      // tính từ việc trên dashboard
}

measure soTruong "Số trường đã áp dụng" truong {
	from = input                                          // người đo nhập
	every = quarter
	source = "Báo cáo của các Sở GD&ĐT"
	evidence = required
}
```
Đơn vị đứng ngay trước `{` là **bắt buộc**. Thuộc tính:

| Thuộc tính | Giá trị | Ghi chú |
|---|---|---|
| `from` | biểu thức, hoặc `input` | Bắt buộc. Biểu thức phải ra số cùng đơn vị khai báo (`UNI02`). |
| `every` | `day` `week` `month` `quarter` `year` | Bắt buộc với `input` (`REQ02`). |
| `source` | chuỗi | Ai đo, lấy từ đâu. Bắt buộc với `input` (`REQ01`). |
| `evidence` | `required` `optional` `none` | Mặc định `none`. `required`: thiếu minh chứng thì số không được tính (`DAT04`). |
| `scope` | `org` `person` | Mặc định `org`. `person`: mỗi người một số (ghi trong `person_measures`). |
| `agg` | `last` `sum` `mean` `min` `max` | (v3) Chỉ với `input`. Khi số liệu ghi theo từng kỳ con (`periods`, §11) thì gộp các kỳ: `last` (mặc định) kỳ cuối danh sách, `sum` cộng (vd số sự cố cả năm), `mean` trung bình (vd thời gian hoạt động trung bình các tháng), `min`, `max`. Kỳ thiếu số thì bỏ qua. |
| `what`, `basis`, `note` | | (v3) Mô tả cho người đọc, §6.10. |

### 6.6 `kpi` — chỉ tiêu

Một KPI có **đúng một cách chấm** (`REQ03` nếu không có, `SYN04` nếu nhiều hơn một):

| Cách chấm | Thuộc tính | Điểm |
|---|---|---|
| **levels** — theo ngưỡng | `formula`, `direction`, `scale`, `levels` [, `target`] | Nội suy trong thang (§8.2) |
| **score** — công thức | `formula`, `score` [, `target`] | Giá trị biểu thức `score` |
| **review** — chấm tay | `review` [, `descriptions`] | Bình quân có trọng số các bên đánh giá (§8.4) |

Thuộc tính đầy đủ:

| Thuộc tính | Giá trị |
|---|---|
| `formula` | Biểu thức số (ngữ cảnh formula, §7.3). Đơn vị **được suy ra**. |
| `unit` | Đơn vị hiển thị (tùy chọn); phải cùng thứ nguyên với công thức (`UNI02`). Mặc định: % nếu không thứ nguyên. |
| `direction` | `up` (càng cao càng tốt) · `down` (càng thấp càng tốt). Bắt buộc với levels (`REQ04`). |
| `scale` | Tên thang. Bỏ trống được nếu trong gói (kể cả gói import) chỉ có đúng một thang. |
| `levels` | Danh sách **ngưỡng vào** level 2, 3, …, n — tức **n − 1 ngưỡng** cho thang n level (`THR01`), cùng đơn vị với KPI (`UNI03`), đơn điệu theo `direction` (`THR02`). |
| `score` | Biểu thức ra tỷ lệ không thứ nguyên, **phải dùng `value`** (`TYP01`). |
| `target` | Hằng số cùng đơn vị KPI, hoặc `input` (mỗi người một mục tiêu, lấy từ `targets` trong số liệu). Với levels: phải bằng ngưỡng vào level target (`THR03`). |
| `review` | `{ self: a%, manager: b%, superior: c% }`, tổng 100% (`WGT04`). |
| `descriptions` | Danh sách chuỗi mô tả từng mức (cho người chấm tay). |
| `every` | Tần suất theo dõi; dày hơn measure đầu vào là `FRQ01`. |
| `evidence`, `note`, `source` | Ghi chú. `source` (chuỗi): số liệu lấy từ đâu. |
| `what`, `basis` | (v3) Đo gì và theo văn bản nào, §6.10. |

Với levels, trình kiểm tra **chứng minh** (không chỉ thử vài giá trị) rằng hàm chấm, với mọi giá
trị thực: nằm trong thang, đơn điệu theo chiều tích cực, và đạt được mọi level (`SCL03` nếu không).

KPI dùng dữ liệu của **từng người** (`isOwner`, `isParticipant`, `isManaged`, measure `scope = person`,
`target = input`) là KPI cá nhân; dùng nó trong `org` là `CTX01`.

### 6.7 `org` và `template` — đối tượng được đánh giá

```kpil
org Cuc "Cục" {
	grading = nd335.XepLoai
	part … 
}

template LanhDaoPhong "Lãnh đạo cấp phòng" for title in ["TP", "PTP"] {
	grading = nd335.XepLoai
	capped_by = org
	part …
}
```
- `org`: tổ chức, tối đa một mỗi gói. Chấm trên **toàn bộ** việc trong kỳ.
- `template … for <điều kiện>`: khuôn cho cá nhân. Điều kiện là biểu thức đúng/sai trên trường của
  người (§7.3: `id name title unit scope`). Mỗi người trong dữ liệu khớp **đúng một** template; khớp
  0 hay nhiều là cảnh báo `TPL02` lúc chấm (người đó không được chấm). Hai template dạng
  `title in [...]` / `title == "…"` có chức danh chung là `TPL01` ngay khi kiểm tra.
- `grading` bắt buộc (`REQ04`). `capped_by = org` (chỉ template): xếp loại người không cao hơn xếp
  loại của tổ chức (hạ xuống, ghi chú `CAP01`).
- Tổng trọng số các part = 100% (`WGT01` cho org, `WGT03` cho template).
- Phần chấm tay (part review và KPI review) chiếm quá `qualitative_max` tổng điểm → `QUA01`.
- `watch = [K1, K2, …]` (v3, tùy chọn): **chỉ báo theo dõi** — KPI được tính và in trong báo cáo
  (`watch`, §12.1) nhưng **không** vào điểm. Mỗi tên phải là kpi có `formula` (`REF01`, `TYP01`),
  không ghi trùng (`REF02`); KPI cá nhân không dùng trong `watch` của org (`CTX01`). KPI chỉ nằm
  trong `watch` vẫn tính là đã dùng (không `USE01`).

### 6.8 `part` — phần đánh giá

```kpil
part ketQua "Kết quả" 70% {
	use nd335.SoLuong                     // dùng KPI đã khai báo
	use DongGop weight 2                  // kèm trọng số
	kpi Rieng "KPI chỉ dùng ở đây" weight 1 {   // KPI cục bộ
		formula = …
		score = value
	}
	score = mean(SoLuong, DongGop, Rieng) // (tùy chọn) công thức gộp điểm riêng
}

part chung "Tiêu chí chung" 30% {
	review = { self: 30%, manager: 70% }   // part chấm tay: không chứa KPI
}
```
- Trọng số part **phải** ghi bằng % (`UNI03`).
- Thuộc tính `what`, `basis`, `note` (v3, §6.10) dùng được ở mọi part.
- Một part là **một trong hai**: (a) danh sách KPI (`use`/`kpi`), có thể kèm `score`; (b) `review`.
  Trộn là `SYN04`; part trống là `REQ03`.
- **Trọng số KPI trong part**, chỉ dùng một kiểu (`WGT05` nếu trộn):
  - *Điểm quan trọng*: số nguyên 1, 2, 3 (không ghi = 1). Tự chia tỷ lệ: `weight 3` + `weight 1` → 75% / 25%.
  - *Tỷ lệ*: `weight 40%`… mọi KPI đều phải có và tổng = 100% (`WGT02`).
- Quá `max_kpis_per_part` KPI (mặc định 10) → `WGT06`.
- `score = <biểu thức>`: trong biểu thức, tên KPI (không kèm gói: `SoLuong`, không phải
  `nd335.SoLuong`) là **điểm** của KPI đó. Kết quả là điểm của part thay cho bình quân có trọng số.

### 6.9 `use`

`use Ten [weight w]` hoặc `use goi.Ten [weight w]`. Tên phải là một kpi (`REF01`). Dùng một KPI
hai lần trong cùng part là `REF02`.

### 6.10 `doc`, `what`, `basis`, `note` — đo gì, theo văn bản nào (v3)

Mỗi KPI nên nói rõ cho người đọc **nó đo cái gì** và **theo văn bản nào**, để chương trình nhúng
(dashboard) hiện được phần giải thích (nút "?") mà không phải viết lại ở chỗ khác.

```kpil
doc KH2027 "Kế hoạch nhiệm vụ năm 2027 của Bộ GDĐT" {
	number = "QĐ …/QĐ-BGDĐT"
	url = "https://…"
	note = "Dự thảo trình xin ý kiến"
}
doc CT57 "Chỉ thị 57-CT/TW"                       // thân tùy chọn

kpi BoGiaoDungHan "Nhiệm vụ Bộ giao xong đúng hạn" {
	what = "Trong các nhiệm vụ Bộ giao đã đến hạn, phần (quy đổi theo hệ số) đã xong đúng hạn"
	basis = [KH2027("Điều 2 khoản 1; PL2 mục XII"), CT57]
	source = "Việc trên dashboard gắn tag KH27"
	formula = …
}
```

- `doc Ten "Tiêu đề" { number, url, note }`: một văn bản căn cứ. Tên chung không gian tên cấp tệp
  (`REF02` nếu trùng). Các thuộc tính đều là chuỗi (`TYP01`). Doc không nơi nào nhắc tới: `USE01`.
- `what` (chuỗi): đo cái gì, viết bằng lời cho người đọc. `note` (chuỗi): ghi chú thêm.
- `basis` (danh sách): mỗi phần tử là tên một doc (`CT57`) hoặc tên doc kèm **vị trí trong văn bản**
  dạng `KH2027("PL2 mục XII.15")`. Tên không phải doc: `REF01` (kèm gợi ý); dạng khác: `TYP01`/`TYP02`.
- Dùng được trong: `kpi`, `measure`, `part`, thân của `param`.
- **`DOC01`** (policy `require_basis`, **mặc định tắt**): KPI được dùng (trong part hoặc watch, gồm cả
  KPI lồng) hoặc measure được dùng mà thiếu `what` hoặc `basis`. Bộ KPI cần truy được tới văn bản
  thì bật: `policy { require_basis = warning }` (hoặc `error`).

---

## 7. Biểu thức, kiểu và ngữ cảnh

### 7.1 Kiểu

| Kiểu | Ví dụ |
|---|---|
| Số (kèm thứ nguyên) | `3`, `30%`, `48 hour`, `doanhThu`, `tasks.count()` |
| Đúng/sai | `done`, `a > b`, `true` |
| Chuỗi | `"QL"`, `title`, `type` |
| Tập việc | `tasks`, `tasks.where(done)` |
| Danh sách | `["CV", "CVC"]` (chỉ dùng sau `in`, và làm giá trị `levels`/`descriptions`) |
| Map | `{ self: 30%, manager: 70% }` (chỉ làm giá trị `review`) |

Sai kiểu là `TYP01`; gọi hàm sai số/loại đối số là `TYP02`.

### 7.2 Toán tử

| Toán tử | Hai vế | Kết quả |
|---|---|---|
| `+ -` | số cùng thứ nguyên | số |
| `* /` | số | số (thứ nguyên nhân/chia) |
| `< <= > >=` | số cùng thứ nguyên | đúng/sai |
| `== !=` | cùng kiểu (số cùng thứ nguyên, chuỗi, đúng/sai) | đúng/sai |
| `x in [a, b]` | phần tử và danh sách cùng kiểu | đúng/sai |
| `&& \|\| !` | đúng/sai | đúng/sai (`&&` `\|\|` đánh giá tắt) |
| `-x` | số | số |

Chia cho 0 lúc chấm: KPI không tính được (`DAT03`, cảnh báo), không làm hỏng cả báo cáo.

### 7.3 Ngữ cảnh — tên nào dùng được ở đâu

| Ngữ cảnh | Ở đâu | Tên dùng được |
|---|---|---|
| **formula** | `formula` của kpi, `from` của measure | `tasks`, measure, kpi (có formula), param, `plan(m)`, `prev(m)`, hàm |
| **row** (một việc) | bên trong `where(…)`, `sum(…)`, `mean(…)`, `min(…)`, `max(…)` của tập việc | trường việc (§7.5), `tag("…")`, param, hàm số |
| **score** | `score` của kpi | `value` (giá trị KPI), `target` (nếu KPI có target), param, hàm |
| **part score** | `score` của part | tên các KPI trong part (= điểm), param, hàm |
| **selector** | điều kiện `for` của template | `id name title unit scope` (chuỗi), hằng |
| **hằng** | param, `levels`, `target`, trọng số, `review`, `level`, grading | số, %, đại lượng, param, `+ - * /` |

Dùng sai chỗ là `CTX01`: ví dụ trường việc ngoài `where` (`formula = errors`), `input` ngoài
`from`/`target`, lồng `tasks` trong `where` của chính nó, KPI tham chiếu ngoài formula.
Tham chiếu vòng (measure/kpi phụ thuộc chính nó) là `REF03`. Tên chưa khai báo là `REF01`
(kèm gợi ý tên gần đúng và danh sách tên dùng được trong ngữ cảnh đó).

### 7.4 Hàm có sẵn

| Hàm | Ý nghĩa |
|---|---|
| `plan(m)` | Giá trị kế hoạch của measure nhập tay `m` (cột `plan` trong số liệu). Chỉ trong formula. |
| `prev(m)` | Giá trị kỳ trước của measure nhập tay `m` (cột `prev`). Chỉ trong formula. |
| `abs(x)` | Trị tuyệt đối. |
| `min(a, b, …)` `max(a, b, …)` | Nhỏ/lớn nhất; các đối số cùng thứ nguyên. |
| `mean(a, b, …)` | Trung bình cộng. |
| `clamp(x, lo, hi)` | Kẹp x vào [lo, hi]. |
| `coalesce(a, b, …)` | Giá trị đầu tiên **tính được** (bỏ qua giá trị thiếu số liệu hoặc chia cho 0). |
| `tag("NQ57")` | (row) Việc có gắn tag này không. |

Trong **part score**, KPI chưa có điểm là "thiếu": `mean`/`min`/`max` bỏ qua giá trị thiếu; phép
tính với giá trị thiếu ra thiếu; `coalesce` chọn nhánh tính được đầu tiên. Part ra thiếu thì bị loại
khỏi tổng (§8.5).

### 7.5 Tập việc và trường của một việc

`tasks` là các việc **thuộc kỳ** (§11.3). Phương thức:

| Phương thức | Kết quả |
|---|---|
| `.where(điều kiện)` | Tập việc con thỏa điều kiện (row) |
| `.count()` | Số việc, đơn vị `task` |
| `.sum(biểu thức)` | Tổng một biểu thức số trên từng việc |
| `.mean(biểu thức)` | Trung bình (tập rỗng → không tính được, `DAT03`) |
| `.min(biểu thức)` `.max(biểu thức)` | Nhỏ/lớn nhất |

Trường của một việc (ngữ cảnh row):

| Trường | Kiểu | Ý nghĩa |
|---|---|---|
| `done` | đúng/sai | `status == "done"` |
| `open` | đúng/sai | chưa xong và chưa hủy |
| `cancelled` `paused` | đúng/sai | trạng thái hủy / tạm dừng |
| `onTime` | đúng/sai | đã xong và ngày xong ≤ hạn |
| `late` | đúng/sai | đã xong và ngày xong > hạn |
| `overdue` | đúng/sai | còn mở và hạn < ngày chốt `as_of` |
| `key` | đúng/sai | việc trọng điểm (★) |
| `tagged` | đúng/sai | có ít nhất một tag (Nghị quyết / NV quan trọng) |
| `proof` | đúng/sai | (v3) việc có minh chứng sản phẩm (trường `proof` của việc trong số liệu) |
| `type` | chuỗi | `chien_luoc` `trong_tam` `thuong_xuyen` `phat_sinh` |
| `group` | chuỗi | nhóm A/B/C/D |
| `unit` `status` `code` | chuỗi | đơn vị (phòng), trạng thái, mã việc |
| `errors` | số | số lỗi lớn của sản phẩm |
| `delays` | số | số lần chậm không có lý do khách quan |
| `weight` | số | hệ số quy đổi sản phẩm (mặc định 1) |
| `daysLate` | thời gian | số ngày trễ (tới ngày xong, hoặc tới `as_of` nếu chưa xong); không trễ = 0 |
| `isOwner` | đúng/sai | *(cá nhân)* người đang được chấm là **người thực hiện chính** |
| `isParticipant` | đúng/sai | *(cá nhân)* là người thực hiện chính, người phối hợp, hoặc lãnh đạo phụ trách |
| `isManaged` | đúng/sai | *(cá nhân)* việc thuộc phạm vi quản lý: `scope` `all` = mọi việc, `unit` = việc của phòng mình, `pct` = việc mình phụ trách |

Khi chấm **tổ chức**, ba trường cá nhân luôn sai — vì thế KPI dùng chúng không được đặt trong org (`CTX01`).

---

## 8. Ngữ nghĩa chấm điểm

Mọi điểm là phân số: 1 = 100% = 100 điểm (thang 100 điểm của NĐ 335 viết 90 điểm là `90%`).

### 8.1 Giá trị KPI

`value` = giá trị `formula` tính trên dữ liệu của chủ thể (tổ chức: toàn bộ việc; cá nhân: toàn bộ
việc nhưng các trường cá nhân tính theo người đó), ở đơn vị gốc. Measure nhập tay lấy từ `measures`
(hoặc `person_measures` nếu `scope = person`). Thiếu số liệu → `DAT02`; số không đọc được / sai
đơn vị → `DAT01`; thiếu minh chứng bắt buộc → `DAT04`. Trong cả ba trường hợp KPI **không có điểm**.

### 8.2 Chấm theo levels

Cho thang có n level, ngưỡng b₁…bₙ₋₁ (bᵢ là ngưỡng vào level i+1), σ = +1 nếu `up`, −1 nếu `down`.
Đặt x = σ·value, cᵢ = σ·bᵢ (dãy c tăng ngặt).

1. **Level** L = 1 + số ngưỡng cᵢ mà x ≥ cᵢ. Giá trị **đúng bằng** ngưỡng thuộc level **cao hơn**.
2. **Khoảng giá trị** của level: [c_{L−1}, c_L). Level 1 và level n có một đầu mở; lấy độ rộng bằng
   khoảng kề bên: level 1 là [c₁ − (c₂ − c₁), c₁), level n là [cₙ₋₁, cₙ₋₁ + (cₙ₋₁ − cₙ₋₂)).
   Chỉ có một ngưỡng (thang 2 level): độ rộng w = max(|c₁|·10%, 1).
3. **Tỷ lệ** p = (x − đầu dưới)/(độ rộng), kẹp vào [0, 1].
4. **Điểm** = lo_L + p·(hi_L − lo_L), trong đó [lo_L, hi_L] là khoảng điểm của level L trong thang;
   làm tròn **xuống** theo `step`; kẹp vào [lo_L, hi_L].

Ví dụ: thang Kém 0–60% / Đạt 70–100% / Giỏi 110–120%, step 10%, `levels = [50%, 80%]`, value 75%:
level Đạt, p = (75 − 50)/(80 − 50) = 0,833, điểm = 70% + 0,833·30% = 95% → làm tròn xuống **90%**.

### 8.3 Chấm theo score

Điểm = giá trị biểu thức `score` với `value` (và `target`). Không kẹp — muốn chặn trên thì viết
`min(value, 100%)`. Nếu KPI có `scale`, level hiển thị là level có khoảng điểm chứa điểm.

### 8.4 Chấm tay (review)

`review = { self: a, manager: b, superior: c }` (tổng 100%). Điểm = Σ tỷ lệ × điểm của bên đó.
Các bên:

| Vai trò | Ai |
|---|---|
| `self` | Tự đánh giá |
| `manager` | Cấp quản lý trực tiếp của người được chấm (trường `manager` của người). **Không dùng cho org** (`REQ05`). |
| `superior` | Cấp trên / người có thẩm quyền đánh giá (với tổ chức: cấp trên của tổ chức) |

Điểm từng bên lấy từ `reviews` trong số liệu (§11.5): `reviews[chủ thể][tên part hoặc tên KPI][vai trò]`.
Thiếu điểm của một bên → `DAT02`, part/KPI đó không có điểm.

### 8.5 Gộp điểm

- **Part có KPI**: nếu có `score` thì điểm part = biểu thức đó; nếu không thì bình quân có trọng số
  điểm các KPI **có điểm** (KPI thiếu bị loại, trọng số chia lại).
- **Tổng** của org/template: bình quân có trọng số điểm các part **có điểm**. Phần trọng số được
  tính gọi là *độ phủ* (coverage); báo cáo ghi "chỉ tính trên x% trọng số" khi < 100%.
- Với `weights_mismatch = bonus` hoặc `as_is` (§10): không chia lại; tổng = Σ trọng số × điểm.
- **Xếp loại**: loại có khoảng chứa tổng điểm. Sau đó `capped_by = org` (nếu có) hạ loại xuống
  bằng loại của tổ chức (`CAP01`), rồi kiểm `limit` trên toàn bộ người cùng grading (`QTA01`).

### 8.6 Chọn template cho từng người

Với mỗi người trong `people`, tính điều kiện `for` của mọi template. Khớp đúng một thì chấm theo
template đó; khớp 0 hoặc nhiều → `TPL02`, bỏ qua người đó. Gói không có template nào thì không
chấm cá nhân (và không cảnh báo).

---

## 9. Tham số và truyền tham số từ ngoài

Tham số là cách **cấu hình** bộ KPI mà không sửa tệp KPIL. Giá trị cuối cùng của một tham số lấy
theo thứ tự ưu tiên **cao → thấp**:

1. Truyền khi chạy: `kpil score … --param tuDanhGia=40%` (lặp lại được), hoặc `Options.Params`
   khi dùng thư viện, hoặc cấu hình của chương trình nhúng (dashboard).
2. Khóa `params:` trong tệp số liệu (§11).
3. Giá trị mặc định trong tệp KPIL.

Giá trị truyền vào là **một biểu thức hằng** dạng chuỗi (`"40%"`, `"2 day"`, `"5"`), được kiểm tra
như giá trị mặc định:

| Lỗi | Mã |
|---|---|
| Không có tham số tên đó | `PAR01` (kèm danh sách tham số có) |
| Không đọc được, hoặc ngoài khoảng `in lo..hi` | `PAR02` |
| Khác thứ nguyên (`"5 VND"` cho tham số giờ) | `UNI03` |
| Số trơn cho tham số % (`"40"`) | `UNI04` |

Khác hệ số được: `--param hanXuLy="2 day"` cho tham số khai báo bằng `hour` là hợp lệ.

**Tham số của gói đã import**: `gói.tên`, ví dụ `--param nd335.mucTruMoiLoi=30%`. Chỉ áp cho lần
import trong lần chạy đó.

Báo cáo và IR luôn ghi giá trị tham số **đã dùng**, đánh dấu tham số được truyền vào. Danh sách
`params` của báo cáo gồm tham số của gói, rồi tham số của từng gói đã import (theo thứ tự bí
danh), tên kèm bí danh: `nd335.mucTruMoiLoi`.

---

## 10. Policy

```kpil
policy {
	weights_sum_100 = warning        // mức độ của một luật: error | warning | info | off
	weights_mismatch = normalize     // cách chấm khi tổng trọng số ≠ 100%
	qualitative_max = 60%
	max_kpis_per_part = 8
}
```

| Khóa | Giá trị | Mặc định | Ảnh hưởng |
|---|---|---|---|
| `weights_sum_100` | error/warning/info/off | error | `WGT01` `WGT02` `WGT03` |
| `weights_mismatch` | `normalize` (chia lại cho tổng) · `bonus` (phần vượt 100% là điểm cộng) · `as_is` (giữ nguyên) | — | **Bắt buộc** khai báo khi hạ `weights_sum_100` khỏi error (`POL01`) |
| `require_source` | mức độ | error | `REQ01` |
| `require_frequency` | mức độ | error | `REQ02` |
| `require_target` | mức độ | error | `REQ03` |
| `frequency_consistency` | mức độ | warning | `FRQ01` |
| `unused` | mức độ | warning | `USE01` |
| `require_basis` | mức độ | **off** | `DOC01` (v3) |
| `quota` | mức độ | warning | `QTA01` |
| `qualitative_max` | % | 50% | Ngưỡng của `QUA01` |
| `max_kpis_per_part` | số nguyên dương | 10 | Ngưỡng của `WGT06` |

Giá trị sai là `POL01`. Luật không có khóa policy là luật cứng, không tắt được.

---

## 11. Tệp số liệu (YAML)

Số liệu **một kỳ**. YAML được đọc chặt: khóa lạ (gõ sai) là lỗi.

```yaml
kpil_data: 3                                  # 2 hoặc 3 (3 có thêm proof, periods)
period: {from: 2026-01-01, to: 2026-12-31}   # bắt buộc
as_of: 2026-12-11                             # ngày chốt (mặc định = period.to)
params:                                       # (tùy chọn) giá trị tham số, §9
  tyLeTuDanhGia: 40%

people:                                       # người (dashboard cung cấp từ bảng nhân sự)
  - {id: tp-ql, name: "Nguyễn Văn A", title: TP, unit: QL, scope: unit, manager: pct1}

tasks:                                        # việc trên dashboard
  - code: QL-26-001
    type: trong_tam          # chien_luoc | trong_tam | thuong_xuyen | phat_sinh
    group: A                 # A | B | C | D
    tags: [NQ57]             # Nghị quyết / NV quan trọng (tùy chọn)
    unit: QL
    owner: cv-ql-1           # người thực hiện chính
    people: [cv-ql-2]        # người phối hợp
    pct: pct1                # Phó Cục trưởng phụ trách
    status: done             # new | doing | done | paused | cancelled
    due: 2026-03-31
    done: 2026-03-28
    errors: 0                # số lỗi lớn
    delays: 0                # số lần chậm không lý do khách quan
    weight: 1                # hệ số quy đổi (mặc định 1)
    key: true                # trọng điểm
    proof: true              # (v3) có minh chứng sản phẩm
    created: 2026-01-05      # (v6, tùy chọn) ngày tạo việc, chỉ dùng khi tua (§19)

measures:                                     # measure nhập tay của tổ chức
  soTruong: 1840                              # chỉ số thực hiện
  giaiNgan: {actual: "41.2 tyDong", plan: "47.5 tyDong", prev: "39 tyDong",
             evidence: "gs://kpi-evidence/2026/giai-ngan.pdf"}
  suCo:                                       # (v3) theo từng kỳ con, cũ → mới; gộp theo agg
    periods:
      - {period: 2026-01, actual: 2, evidence: "gs://…/t1.pdf"}
      - {period: 2026-02, actual: 0, evidence: "gs://…/t2.pdf"}

person_measures:                              # measure scope = person
  cv-ql-1: {soBaiViet: 12}

reviews:                                      # điểm chấm tay
  org:                                        # chủ thể: "org" hoặc id người
    chung: {self: 92%, superior: 88%}         # tên part hoặc tên KPI → vai trò → điểm
  cv-ql-1:
    chung: {self: 90%, manager: 85%}

targets:                                      # target = input: mục tiêu riêng từng người
  cv-ql-1: {SoBaiViet: 10}
```

**`periods`** (v3): khi có, số `actual` / `plan` của measure lấy từ các kỳ trong danh sách, gộp theo
`agg` của measure (§6.5); `prev` vẫn lấy ở cấp measure. Kỳ không có số của trường cần thì bỏ qua;
không kỳ nào có thì `DAT02`. Measure `evidence = required` thì **mỗi kỳ được dùng** phải có `evidence`
(`DAT04`). Khóa lạ trong một kỳ được bỏ qua (như trong measure).

### 11.1 Con số trong số liệu

Số (`12`, `1.2e9`) hoặc chuỗi kèm đơn vị (`"30%"`, `"48 hour"`, `"1.2e9 VND"`, `"80000 VND/employee"`).
Số trơn nhận đơn vị của measure, **trừ** khi đơn vị là % (mơ hồ → `DAT01`, viết `"30%"`).
Điểm review **phải** ghi bằng %.

### 11.2 Người

`scope`: `none` (không quản lý), `unit` (quản lý việc của phòng `unit`), `pct` (quản lý việc mình phụ
trách — trường `pct` của việc), `all` (mọi việc). `manager`: id người quản lý trực tiếp (người chấm
vai trò `manager`). Trùng id là `DAT01`.

### 11.3 Việc thuộc kỳ

Một việc thuộc kỳ nếu: hạn nằm trong kỳ, **hoặc** ngày xong nằm trong kỳ, **hoặc** còn mở mà hạn
trước kỳ (nợ đọng từ kỳ trước).

(v5) Số liệu ghi `tasks_chosen: true` thì **mọi** việc trong tệp thuộc kỳ, không lọc lại: chương trình
nhúng đã tự chọn (§18.3).

### 11.4 Kiểm tra số liệu

Số liệu nhắc tới thứ không có trong bộ KPI (measure lạ, người lạ, measure tự tính mà lại nhập tay)
là cảnh báo `DAT05`.

---

## 12. Dạng trung gian IR

`kpil ir` xuất bộ KPI **đã kiểm tra** dưới dạng dữ liệu (YAML mặc định, `--json` cho JSON) để
chương trình khác dùng mà không phải tự viết bộ phân tích cú pháp. Đặc điểm:

- Mọi đại lượng đã quy về **đơn vị gốc**; mọi tỷ lệ là phân số (`30%` → `0.3`).
- Tham số đã thay giá trị cuối cùng (kể cả giá trị truyền vào).
- Gói đã import (cả truyền kèm lẫn nhúng sẵn) nằm trong khóa `std`, theo bí danh.
- Biểu thức là cây:

| Nút | Ý nghĩa |
|---|---|
| `{num: 0.3}` | Số (đơn vị gốc) |
| `{str: "QL"}` · `{bool: true}` | Chuỗi · đúng/sai |
| `{ref: "doanhThu"}` · `{ref: "nd335.SoLuong"}` | Tên |
| `{list: [...]}` | Danh sách |
| `{op: "/", args: [a, b]}` | Phép toán (`-` và `!` một ngôi có một `args`) |
| `{call: "min", args: [...]}` | Gọi hàm |
| `{method: "where", recv: x, args: [...]}` | Gọi phương thức trên tập việc |

Khóa cấp cao nhất: `kpil_ir` (phiên bản, hiện là `"3"`), `package`, `imports`, `units`, `params`,
`measures`, `kpis`, `scales`, `gradings`, `org`, `templates`, `docs`, `std`. Xem kiểu `IR` trong `ir.go`.

Thêm ở v3 (mọi khóa mới đều **có thể vắng**, chương trình đọc IR phải chịu được khi thiếu):

| Ở đâu | Khóa |
|---|---|
| cấp cao nhất | `docs: [{name, title, number, url, note}]` (gói chuẩn: trong `std.<bí danh>.docs`) |
| `kpis[]`, `local_kpis[]` | `what`, `note`, `source`, `basis: [{doc, at}]`, `formula_words` (công thức bằng lời, §12.2) |
| `parts[]` | `what`, `note`, `basis` |
| `measures[]` | `agg` (chỉ measure nhập tay), `what`, `note`, `basis` |
| `params[]` | `type: "bool"` cho tham số có/không — khi đó `value` là `true`/`false` và không có `unit`; `what`, `note`, `basis` |
| `org`, `templates[]` | `watch: ["Ten", "goi.Ten"]` |

### 12.1 Báo cáo chấm điểm (v3)

`kpil score --json` trả `{issues, report}`. Thêm ở v3 trong `report`:

- Mỗi KPI trong `parts[].items[]`:
  - `terms: [{label, value, unit}]` — **các số thành phần** của công thức, theo thứ tự xuất hiện,
    không lặp: mỗi phép `count/sum/mean/min/max` trên tập việc, mỗi measure, mỗi `plan(m)`/`prev(m)`,
    mỗi KPI được tham chiếu. `label` là phần công thức đó viết bằng lời (§12.2). `value` theo đơn vị
    hiển thị: `count` có `unit: "task"`; tổng thời gian ra `day`; số trơn (vd tổng hệ số) không có
    `unit`; measure theo đơn vị khai báo. Không tính được (thiếu số liệu…) thì không có `value`.
  - `threshold: {below, above}` (chỉ KPI chấm theo levels): ngưỡng gần nhất **≤** giá trị và gần nhất
    **>** giá trị, mỗi cái `{value, level_name}` — `value` theo đơn vị hiển thị, `level_name` là mức
    mà ngưỡng đó mở ra theo chiều tích cực. Ở mức thấp nhất thì không có `below` (KPI `up`), ở mức
    cao nhất không có `above`.
- Mỗi org/người: `watch: [{kpi, title, value, unit, note, note_ref}]` — chỉ báo theo dõi (§6.7), không vào điểm.
- KPI (`parts[].items[]`), part và chỉ báo theo dõi không tính được có `note` (thông báo) và
  `note_ref` (§13.1): cùng nội dung với chẩn đoán đã gây ra nó.
- `issues[]`: mỗi chẩn đoán số liệu có thể có `ref` (§13.1).

### 12.2 Công thức bằng lời

`formula_words` và nhãn `terms[].label` viết công thức bằng tiếng Việt, giống hệt nhau ở mọi bản cài
đặt: `tasks.where(c)` → `việc [c]`, `.count()` → `số việc [c]`, `.sum(x)` → `tổng x của việc [c]`
(`mean` → trung bình, `min` → nhỏ nhất, `max` → lớn nhất); `&&` → `và`, `||` → `hoặc`, `==` → `là`,
`!=` → `khác`, `in` → `thuộc`; trường việc theo nghĩa (`done` → "đã xong", `!cancelled` → "chưa huỷ",
`onTime` → "xong đúng hạn", `proof` → "có minh chứng sản phẩm", `isOwner` → "mình là người thực hiện
chính"…); `tag("X")` → `gắn X`; `plan(m)` → `kế hoạch m`; tên measure, param, kpi thay bằng tiêu đề.
Bảng đầy đủ: `words.go`.

**Hai cách cho bản cài đặt khác** (ví dụ Rust trong dashboard): (1) đọc IR do `kpil` sinh ra — đơn
giản nhất; (2) tự viết bộ phân tích theo §3–§4 và chạy bộ kiểm thử tuân thủ §15.

---

## 13. Chẩn đoán (mã lỗi)

Mỗi chẩn đoán gồm: **mã**, **mức độ** (lỗi / cảnh báo / ghi chú), **vị trí** `tệp:dòng:cột`
(cột đếm theo ký tự Unicode, bắt đầu từ 1), **chủ thể** (vd `kpi K`, `org O › part p`), **thông
báo**, và có thể có **gợi ý** (↳). Có lỗi (mức error) thì bộ KPI **không hợp lệ** (`kpil check`
thoát mã 1).

Vị trí "thiếu cái gì đó" (thiếu dấu phẩy, biểu thức bỏ dở cuối dòng…) chỉ vào **cuối dòng nơi cần
thêm**, không phải đầu dòng sau.

<!-- BẢNG LUẬT: sinh bằng `kpil rules` -->
| Mã | Mặc định | Khóa policy | Ý nghĩa |
|---|---|---|---|
| `SYN01` | error | — | Lỗi từ vựng (ký tự, số, chuỗi viết sai) |
| `SYN02` | error | — | Lỗi cú pháp |
| `SYN03` | error | — | Đơn vị hoặc đại lượng viết sai |
| `SYN04` | error | — | Dòng hoặc thuộc tính không được phép ở đây |
| `SYN05` | error | — | Thuộc tính khai báo hai lần |
| `PKG01` | error | — | Gói (package/import) không hợp lệ |
| `REF01` | error | — | Tên chưa được khai báo |
| `REF02` | error | — | Tên bị khai báo trùng |
| `REF03` | error | — | Tham chiếu vòng tròn |
| `TYP01` | error | — | Sai kiểu (số / đúng-sai / chuỗi / tập việc) |
| `TYP02` | error | — | Gọi hàm sai số đối số hoặc sai loại đối số |
| `TYP03` | error | — | Cần một giá trị hằng (tính được khi kiểm tra) |
| `CTX01` | error | — | Dùng sai ngữ cảnh |
| `UNI01` | error | — | Phép tính trên hai đại lượng khác đơn vị |
| `UNI02` | error | — | Đơn vị khai báo khác đơn vị suy ra từ công thức |
| `UNI03` | error | — | Giá trị khác đơn vị với nơi dùng |
| `UNI04` | error | — | Số trơn mơ hồ (cần ghi rõ % hoặc đơn vị) |
| `THR01` | error | — | Số ngưỡng không khớp số mức của thang |
| `THR02` | error | — | Thứ tự ngưỡng mâu thuẫn với chiều tích cực |
| `THR03` | error | — | Mục tiêu khác ngưỡng vào mức 'đạt mục tiêu' |
| `SCL01` | error | — | Thang mức điểm (scale) không hợp lệ |
| `SCL02` | error | — | Bảng xếp loại (grading) không hợp lệ |
| `SCL03` | error | — | Hàm chấm điểm ra ngoài thang hoặc không đơn điệu |
| `WGT01` | error | `weights_sum_100` | Tổng trọng số các part của org ≠ 100% |
| `WGT02` | error | `weights_sum_100` | Tổng trọng số % các KPI trong part ≠ 100% |
| `WGT03` | error | `weights_sum_100` | Tổng trọng số các part của template ≠ 100% |
| `WGT04` | error | — | Tổng tỷ lệ các bên đánh giá (review) ≠ 100% |
| `WGT05` | error | — | Trộn hai kiểu trọng số, hoặc điểm quan trọng ngoài 1–3 |
| `WGT06` | warning | `max_kpis_per_part` | Quá nhiều KPI trong một part — trọng số bị pha loãng |
| `PAR01` | error | — | Tham số truyền vào không tồn tại |
| `PAR02` | error | — | Giá trị tham số ngoài khoảng cho phép |
| `POL01` | error | — | Policy khai báo sai |
| `REQ01` | error | `require_source` | Thiếu nguồn dữ liệu |
| `REQ02` | error | `require_frequency` | Thiếu tần suất đo |
| `REQ03` | error | `require_target` | KPI không có cách chấm điểm (không có mục tiêu đo được) |
| `REQ04` | error | — | Thiếu thuộc tính bắt buộc |
| `REQ05` | error | — | Vai trò đánh giá không hợp lệ |
| `FRQ01` | warning | `frequency_consistency` | KPI đo dày hơn dữ liệu đầu vào |
| `TPL01` | error | — | Hai template có thể cùng áp cho một người |
| `QUA01` | warning | `qualitative_max` | Phần chấm tay (review) chiếm tỷ trọng vượt trần |
| `USE01` | warning | `unused` | Khai báo nhưng không được dùng |
| `DOC01` | off | `require_basis` | KPI hoặc measure thiếu mô tả đo gì (what) hoặc văn bản căn cứ (basis) |
| `DOC02` | warning | — | Chữ mô tả ghi cứng giá trị của một tham số |
| `HOST01` | error | — | Bộ KPI dùng thứ mà chương trình nhúng không gửi |
| `DAT01` | error | — | Số liệu không hợp lệ |
| `DAT02` | error | — | Thiếu số liệu |
| `DAT03` | warning | — | Không tính được (chia cho 0, tập việc rỗng…) |
| `DAT04` | error | — | Thiếu minh chứng bắt buộc |
| `DAT05` | warning | — | Dữ liệu nhắc tới thứ không có trong bộ KPI |
| `DAT06` | warning | — | Việc đã xong nhưng thiếu ngày xong |
| `DAT07` | warning | — | Số liệu không có kỳ nên không tua được (§19) |
| `TPL02` | warning | — | Người không khớp template nào, hoặc khớp nhiều template |
| `QTA01` | warning | `quota` | Vượt giới hạn tỷ lệ xếp loại (limit) |
| `CAP01` | info | — | Xếp loại bị giới hạn bởi kết quả của tổ chức |

Nhóm mã: `SYN` cú pháp · `PKG` gói · `REF` tên · `TYP` kiểu · `CTX` ngữ cảnh · `UNI` đơn vị ·
`THR` ngưỡng · `SCL` thang/xếp loại · `WGT` trọng số · `PAR` tham số · `POL` policy · `REQ` thiếu
thuộc tính · `FRQ` tần suất · `TPL` template · `QUA` chấm tay · `USE` không dùng · `DOC` mô tả, căn cứ · `DAT` số liệu ·
`QTA` hạn mức xếp loại · `CAP` trần xếp loại. Mã `DAT`, `TPL02`, `QTA01`, `CAP01` chỉ xuất hiện
khi chấm điểm (`kpil score`).

### 13.1 `ref`: chẩn đoán số liệu nói tới cái gì (v3)

`message` viết cho người lập bộ KPI (có tên kỹ thuật, đường dẫn trong tệp số liệu). Chương trình
nhúng (dashboard) cần biết **thiếu cái gì** để tự viết lại bằng lời của mình và chỉ chỗ sửa, nên
chẩn đoán `DAT01`–`DAT06` lúc chấm có thêm `ref` (JSON/YAML), **không** phải tách chữ trong
`message`. Ghi chú của KPI, part, chỉ báo theo dõi không tính được có cùng nội dung ở `note_ref`.

| Khóa | Ý nghĩa |
|---|---|
| `kind` | `measure` · `review` · `target` · `tasks` · `expr` · `task` · `person` |
| `name` | `measure`: tên measure (như trong `measures:` của số liệu); `review`: tên part hoặc KPI chấm tay; `target`: tên KPI; `expr`: biểu thức (như trong `message`); `task`: mã việc; `person`: id người |
| `title` | tiêu đề của measure / part / KPI đó (tiếng Việt, như trong mã KPIL); `task`: tên việc; `person`: tên người; trống nếu không có |
| `field` | `measure`: `actual` · `plan` · `prev` (số nào thiếu / sai); `review`: các vai trò thiếu hoặc sai, cách nhau `, ` (vd `self, superior`); `task`: `code` (trùng mã) · `status` (sai) · `done` (thiếu ngày xong) · `due` (thiếu hạn); `person`: `id` (trùng) · `scope` (sai) · `person_measures` / `reviews` (id ghi ở đó không có trong `people`); `measure` với `DAT05`: `unknown` (không có trong bộ KPI) · `computed` (tính từ việc, không nhập tay) · `person` (số từng người, phải ghi ở `person_measures`) |
| `period` | `measure` ghi theo kỳ (`periods`): kỳ thiếu minh chứng hoặc có số sai |
| `kpi`, `kpi_title` | KPI đang chấm khi gặp chẩn đoán (KPI đầu tiên nếu nhiều KPI cùng gặp, vì mỗi chẩn đoán chỉ báo một lần mỗi chủ thể); KPI gói chuẩn ghi `bídanh.Tên` |

Khóa trống thì không ghi. Khi nào có `ref`:

| Mã | Trường hợp | `ref` |
|---|---|---|
| `DAT02` | thiếu số của measure nhập tay | `{kind: measure, name, title, field}` |
| `DAT04` | thiếu minh chứng bắt buộc | `{kind: measure, name, title, field[, period]}` |
| `DAT01` | số của measure đọc không được / sai đơn vị | `{kind: measure, name, title, field[, period]}` |
| `DAT02` | thiếu điểm chấm tay | `{kind: review, name, title, field}` (`field` = vai trò thiếu) |
| `DAT01` | điểm chấm tay sai / ngoài 0%–120% | `{kind: review, name, title, field}` (`field` = vai trò) |
| `DAT02`, `DAT01` | `target = input` thiếu / sai mục tiêu | `{kind: target, name, title}` |
| `DAT03` | chia cho 0 mà mẫu số là phép tính trên tập việc (`count/sum/mean/min/max`) | `{kind: tasks}` — chưa có việc nào để tính |
| `DAT03` | chia cho 0 mà mẫu số là measure `m` hoặc `plan(m)` / `prev(m)` | `{kind: measure, name, title, field}` |
| `DAT03` | chia cho 0, mẫu số là biểu thức khác | `{kind: expr, name: biểu thức}` |
| `DAT03` | `mean/min/max` trên tập việc rỗng | `{kind: tasks}` |
| `DAT01` | việc trùng mã / `status` sai / thiếu `due` | `{kind: task, name: mã, title: tên việc, field: code \| status \| due}` |
| `DAT06` | việc `done` thiếu ngày xong | `{kind: task, name: mã, title: tên việc, field: done}` |
| `DAT01` | người trùng `id` / `scope` sai | `{kind: person, name: id, title: tên, field: id \| scope}` |
| `DAT05` | `person_measures` / `reviews` ghi người không có trong `people` | `{kind: person, name: id, field: person_measures \| reviews}` |
| `DAT05` | số trong `measures:` không dùng được | `{kind: measure, name, title, field: unknown \| computed \| person}` |

Các chẩn đoán khác không có `ref`. Kèm mọi `ref` lúc chấm một KPI là `kpi`, `kpi_title` của KPI đó
(`task`, `person`, `DAT05` được kiểm tra trước khi chấm nên không có).

---

## 14. Gói nd335

Gói này là **nội dung** viết bằng KPIL, không phải một phần của ngôn ngữ. Nguồn duy nhất:
`packages/nd335/nd335.kpil`.

### `nd335` — Nghị định 335/2025/NĐ-CP

Đánh giá, xếp loại công chức theo kết quả, sản phẩm (hiệu lực 01/01/2026). Xem mã nguồn đầy đủ:
`kpil std nd335`.

| Thành phần | Nội dung |
|---|---|
| `param mucTruMoiLoi` | Mức trừ điểm chất lượng mỗi lỗi lớn của một sản phẩm, mặc định 25%, trong 0%..100% |
| `param mucTruMoiLanCham` | Mức trừ điểm tiến độ mỗi lần chậm không lý do khách quan, mặc định 25% |
| `param tinhHeSo` | (v4) Có/không tính hệ số quy đổi (`weight`) ở Số lượng (a); mặc định có. Bộ KPI năm chưa dùng hệ số đặt `nd335.tinhHeSo=false` |
| `grading XepLoai` | ≥ 90% Hoàn thành xuất sắc · ≥ 70% Hoàn thành tốt · ≥ 50% Hoàn thành · < 50% Không hoàn thành; `limit` xuất sắc ≤ 20% số hoàn thành tốt |
| `scale Muc5` | 5 mức: 0–65%, 70–80%, 85–95%, 100–110% (target), 115–120%; step 5% |
| `kpi SoLuong` (a) | Sản phẩm (quy đổi theo `if(tinhHeSo, weight, 1)`) đã xong / được giao, của người thực hiện chính; tối đa 100% |
| `kpi ChatLuong` (b) | Trung bình trên sản phẩm đã xong của max(0, 1 − mucTruMoiLoi × số lỗi) |
| `kpi TienDo` (c) | Trung bình trên sản phẩm đã xong của max(0, 1 − mucTruMoiLanCham × số lần chậm) |
| `kpi LinhVucPhuTrach` (d) | Việc trong phạm vi quản lý xong đúng hạn / việc trong phạm vi quản lý |

Công chức: điểm kết quả = (a + b + c)/3. Lãnh đạo: thêm (d) và các tiêu chí năng lực chấm tay
(đ, e), bình quân 6 tiêu chí. Viết bằng `score = mean(SoLuong, ChatLuong, TienDo)` trong part.

---

## 15. Kiểm thử tuân thủ cho bản cài đặt khác

`tests/conformance/NNN-ten/` — mỗi thư mục một ca: các tệp `*.kpil` (một gói, có thể kèm gói được import), `data.yaml`
(tùy chọn) và `expect.yaml`. Định dạng `expect.yaml` mô tả trong `tests/conformance/README.md`.
Một bản cài đặt **tuân thủ** khi với mọi ca: tập chẩn đoán (mã, mức độ, dòng, cột nếu có ghi) khớp
**đúng** (không thừa, không thiếu) và điểm, xếp loại khớp tới 1e-6.

Bộ ca được sinh bằng `python3 tools/gen_conformance.py`; thêm ca mới thì sửa tệp đó rồi sinh lại.

---

## 16. Sổ tay viết KPIL (cho người và LLM)

### 16.1 Quy tắc vàng

1. Dòng đầu: `package ten`. Cần NĐ 335 thì `import "nd335"` và truyền kèm `packages/nd335/nd335.kpil`.
2. Mọi tỷ lệ, trọng số, điểm, ngưỡng xếp loại viết bằng **%**: `30%`, không viết `0.3` hay `30`.
3. Số kèm đơn vị: **có dấu cách** `48 hour`; nhiều thành phần thì **ngoặc** `80000 (VND/employee)`.
4. Thuộc tính viết `ten = giá-trị`, mỗi thuộc tính một dòng. Trong `{ }` của `review` viết `khóa: giá-trị`.
5. Một KPI có **đúng một** trong: `levels` (kèm `direction`, `scale`), `score`, `review`.
6. `levels` có **(số level của thang − 1)** ngưỡng, tăng dần nếu `up`, giảm dần nếu `down`.
7. Trường của việc (`done`, `errors`, `isOwner`…) **chỉ** dùng bên trong `tasks.where(…)`/`.sum(…)`/`.mean(…)`.
8. KPI có `isOwner`/`isParticipant`/`isManaged` là KPI cá nhân: chỉ dùng trong `template`.
9. `org` không có vai trò `manager` — dùng `self` và `superior`.
10. Trọng số part cộng đủ 100%; trọng số KPI trong part dùng 1–3 **hoặc** % (đủ 100%), không trộn.
11. Không ghi tên người trong KPIL; chọn người bằng `template … for title in [...]`.
12. Cấu hình hay đổi (tỷ lệ 30/70, mục tiêu năm…) đặt thành `param` để đổi từ ngoài; lựa chọn có/không dùng `param x = false`.
13. KPI dùng để đánh giá thật thì ghi `what` (đo gì) và `basis` (theo văn bản nào, khai báo bằng `doc`); bật `policy { require_basis = warning }` để máy nhắc.
14. Số cần theo dõi nhưng không chấm điểm: đặt vào `watch = [...]` của org/template, đừng nhét vào part.

### 16.2 Đúng và sai

| ❌ Sai | Mã | ✅ Đúng |
|---|---|---|
| `levels = [50, 80]` (KPI tỷ lệ) | UNI04 | `levels = [50%, 80%]` |
| `param a = 5km` | SYN01 | `param a = 5 km` |
| `param x = 80000 VND/employee` | SYN03 | `param x = 80000 (VND/employee)` |
| `formula = tasks.where(done & onTime)…` | SYN01 | `tasks.where(done && onTime)…` |
| `review = {self = 30%, manager = 70%}` | SYN02 | `review = {self: 30%, manager: 70%}` |
| `formula: 1` | SYN02 | `formula = 1` |
| `kpi K “Tên” {` | SYN01 | `kpi K "Tên" {` |
| `a < b < c` | SYN02 | `a < b && b < c` |
| `formula = errors` | CTX01 | `formula = tasks.where(done).mean(errors)` |
| `tasks.where(daysLate > 3)` | UNI01 | `tasks.where(daysLate > 3 day)` |
| `formula = tien + gio` (VND + hour) | UNI01 | Chỉ cộng cùng thứ nguyên |
| `score = 100%` | TYP01 | `score = min(value, 100%)` — score phải dùng `value` |
| `levels = [90%, 80%]` với `direction = up` | THR02 | `levels = [80%, 90%]` |
| `levels = [50%, 70%, 90%]` với thang 5 level | THR01 | 4 ngưỡng |
| `"Tốt" >= 80` | UNI04 | `"Tốt" >= 80%` |
| `"Tốt" > 80%` | SCL02 | `"Tốt" >= 80%` |
| `part chung 30 { … }` | UNI03 | `part chung 30% { … }` |
| `use A weight 2` + `use B weight 50%` | WGT05 | Một kiểu trọng số |
| `use A weight 5` | WGT05 | 1, 2 hoặc 3 |
| org: `review = {self: 30%, manager: 70%}` | REQ05 | `{self: 30%, superior: 70%}` |
| `measure m VND { from = input }` | REQ01 REQ02 | thêm `source = "…"` và `every = month` |
| `kpi K { formula = … }` (không cách chấm) | REQ03 | thêm `levels`/`score`/`review` |
| `formula = a / b` mà measure `a` có `from = b`, `b` có `from = a` | REF03 | Bỏ vòng |
| `template A for title in ["CV","CVC"]` + `template B for title in ["CVC"]` | TPL01 | Mỗi chức danh một template |
| Biểu thức xuống dòng trước toán tử | SYN02 | Để toán tử ở **cuối** dòng trên |

### 16.3 Khuôn mẫu hay dùng

```kpil
// Tỷ lệ việc xong đúng hạn của tổ chức
formula = tasks.where(done && onTime).count() / tasks.where(!cancelled).count()

// Tỷ lệ việc trọng tâm/chiến lược xong đúng hạn
formula = tasks.where((type == "chien_luoc" || type == "trong_tam") && done && onTime).count() /
	tasks.where((type == "chien_luoc" || type == "trong_tam") && !cancelled).count()

// Việc gắn Nghị quyết 57
formula = tasks.where(tag("NQ57") && done).count() / tasks.where(tag("NQ57")).count()

// Số ngày trễ bình quân của việc đã xong
formula = tasks.where(done).mean(daysLate)
unit = day

// So với kế hoạch / kỳ trước (measure nhập tay)
formula = doanhThu / plan(doanhThu)
formula = (doanhThu - prev(doanhThu)) / prev(doanhThu)

// Điểm vượt mục tiêu tối đa 120%
score = min(value / mucTieu, 120%)

// Có việc gắn NQ thì tính thêm 10%, không có thì chỉ (a+b+c)/3
score = coalesce(mean(SoLuong, ChatLuong, TienDo) * 90% + DongGop * 10%, mean(SoLuong, ChatLuong, TienDo))

// Điểm cá nhân lấy một phần từ kết quả của tổ chức: template dùng lại KPI cấp tổ chức
// (KPI không dùng isOwner/isManaged thì cho cùng một kết quả với mọi người)
param tyLeKetQuaCuc = 60% in 0%..100%
part ketQuaCuc "Kết quả của Cục" tyLeKetQuaCuc {
	use TyLeVanBanHoanThanh weight 3
	use GiaiNgan weight 2
}
part caNhan "Sản phẩm của bản thân" 100% - tyLeKetQuaCuc {
	use nd335.SoLuong
	use nd335.ChatLuong
	use nd335.TienDo
}

// Tự đánh giá 30%, cấp trên 70% — đổi được bằng --param tuDanhGia=40%
param tuDanhGia = 30% in 0%..50%
review = { self: tuDanhGia, manager: 100% - tuDanhGia }
```


---

## 17. Phiên bản 4: hợp đồng với chương trình nhúng

Bộ KPI và chương trình nhúng (dashboard) gặp nhau ở tệp số liệu. v4 làm hợp đồng đó **tường minh**:
bộ KPI không nhắc tới tên người, tên measure "đặc biệt" hay quy ước ngầm; chương trình nhúng khai báo
nó gửi được gì, và trình kiểm tra báo ngay khi hai bên không khớp.

### 17.1 `Host` và `HOST01`

Chương trình nhúng truyền khi kiểm tra (`Options.Host` / `Options::host`; CLI không truyền = không
kiểm tra):

| Khóa | Ý nghĩa |
|---|---|
| `task_fields` | Trường của việc chương trình thật sự điền (tên như §7.5: `done`, `proof`, `weight`…) |
| `periods` | Có gửi số nhập tay theo từng kỳ con (`periods`, §11) không |
| `feeds` | Tên các nguồn số liệu tự động gửi trong `feeds:` |
| `person_attrs` | Tên các thuộc tính người gửi trong `people[].attrs` |

`HOST01` (lỗi), mỗi thứ một lần, ở chỗ dùng đầu tiên, tính cả gói được import: trường việc không
có trong `task_fields`; measure có `agg` khác `last` mà `periods` sai; `feed("x")` không có trong
`feeds`; `attr("k")` không có trong `person_attrs`. Chỉ kiểm tra khi không còn lỗi khác.

### 17.2 `{tham số}` trong `what` / `note` và `DOC02`

Trong `what`, `note` (kpi, measure, part, param), `{ten}` hoặc `{goi.ten}` được thay bằng giá trị
đang dùng của tham số (kể cả giá trị truyền từ ngoài, §9): số viết như giá trị (`25%`, `2 day`), tham
số có/không là `có` / `không`. IR và báo cáo ghi chữ đã thay. `{x}` không phải tham số: `REF01`.

`DOC02` (cảnh báo): `what` / `note` của một KPI chứa đúng giá trị mặc định (như viết trong tệp) của
một tham số mà `formula` hoặc `score` của KPI đó dùng, đứng riêng (không dính chữ số). Đổi tham số thì
chữ sai; gợi ý viết `{ten}`.

### 17.3 `from = feed("ten")`

Measure lấy số từ nguồn tự động chương trình nhúng gửi trong khóa `feeds:` của tệp số liệu (cùng dạng
measure nhập tay: `actual`, `plan`, `prev`, `evidence`, `periods`). Tên viết thường `[a-z][a-z0-9_]*`,
dạng chuỗi (`TYP02` nếu sai). Tên measure tuỳ ý. `plan(m)`, `prev(m)`, `agg` dùng được như measure nhập
tay; không cần `source`, `every`. `feed(…)` ở chỗ khác: `CTX01`. Thiếu số: `DAT02` (`ref` chỉ tới
measure); số ghi trong `measures:` cho measure lấy từ feed: `DAT05` (bỏ qua). IR: `measures[].feed`.

### 17.4 `kind`, `attrs`, `attr("…")`

Người trong tệp số liệu có thêm `kind` (chuỗi, vd `can_bo`, `co_so_gd`) và `attrs` (map chuỗi → chuỗi,
vd `{khoi: P1}`). Trong điều kiện `for` của template: tên `kind`, hàm `attr("khoi")` (thuộc tính
không có = `""`). `attr` ngoài `for`: `CTX01`; đối số không phải chuỗi: `TYP02`. Chọn người theo loại,
thuộc tính thay cho `id == "…"` (quy tắc vàng 11, §16.1): đổi người phụ trách thì sửa dữ liệu, không
sửa bộ KPI.

```kpil
template PCT1 "Phó Cục trưởng khối P1" for title == "pho_cuc_truong" && attr("khoi") == "P1" { … }
template CoSo "Cơ sở giáo dục" for kind == "co_so_gd" { … }
```

### 17.5 `if(c, a, b)`

`a` nếu điều kiện đúng/sai `c` đúng, không thì `b`; chỉ tính nhánh được chọn. `c` phải đúng/sai
(`TYP01`), `a`, `b` là số cùng đơn vị (`TYP01`, `UNI01`). Dùng được ở mọi ngữ cảnh biểu thức, vd
`tasks.where(done).sum(if(tinhHeSo, weight, 1))`. Bằng lời: `(a nếu c, không thì b)`.

---

## 18. Phiên bản 5: loại đối tượng, tên đơn vị, việc đã chọn

### 18.1 `subject` — loại đối tượng được chấm

Một bộ KPI chấm nhiều loại đối tượng: tổ chức, lãnh đạo, cán bộ, trường, vùng… `subject` đặt tên và
mô tả từng loại để chương trình nhúng trình bày (dashboard: mỗi loại một tab). **Không ảnh hưởng điểm.**

```kpil
subject truong "Trường" {
	what = "41 cơ sở giáo dục đại học trực thuộc Bộ, chấm theo công bố quốc tế và nhiệm vụ Bộ giao."
	kind = "co_so_gd"     // people[].kind của loại này trong tệp số liệu
	map  = "vietnam"      // (tuỳ chọn) tên bản đồ chương trình nhúng giữ
}

template CoSoGD "Cơ sở giáo dục" for kind == "co_so_gd" {
	subject = truong
	…
}
```

- Thuộc tính: `what`, `note` (chuỗi, có `{tham số}` §17.2), `kind`, `map` (chuỗi chữ thường, số, `_`,
  `-`, bắt đầu bằng chữ; sai: `TYP02`). Thân tuỳ chọn.
- `subject = ten` ghi trong `org` hoặc `template` (tuỳ chọn). Nhiều template cùng một subject là cùng
  một nhóm. Tên không phải subject: `REF01`. Subject không nơi nào dùng: `USE01`.
- `kind` chỉ báo cho chương trình nhúng cần gửi danh sách nào; chọn người vẫn do điều kiện `for`.
- `map` không phải đường dẫn tệp: chương trình nhúng không có bản đồ tên đó thì không hiện bản đồ.
- IR: `subjects: [{name, title, what, note, kind, map}]` theo thứ tự khai báo; `org.subject`,
  `templates[].subject`. Bộ không khai `subject` thì không có các khóa này.

### 18.2 Tên đọc của đơn vị

`unit tyDong "tỷ đồng" = 1000000000 VND`, `unit truong "trường", nguoi "người"`. Chuỗi sau tên là chữ
hiện cho người đọc. Công thức, số liệu và báo cáo vẫn dùng tên (`tyDong`). IR: `units[].title`.

### 18.3 `tasks_chosen`

Khóa cấp tệp của số liệu. `true`: chương trình nhúng đã chọn đúng các việc của kỳ, KPIL không áp luật
§11.3. Dùng khi một việc được chuyển kỳ, hoặc hạn đã dời ra ngoài kỳ nhưng việc vẫn tính cho kỳ này.

---

## 19. Phiên bản 6: tua số liệu, data demo

### 19.1 Tua về một ngày

Cho số liệu của cả kỳ và một ngày `D`, trả số liệu **như đã biết ở cuối ngày D**, rồi chấm bình
thường. Cách chấm không đổi; số liệu gốc không đổi. Go `(*Data).At(day)`, Rust `Data::at(day)`, CLI
`kpil score … --data s.yaml --at 2027-06-30` (cả `explain`). `D` ngoài `period` là lỗi.

| Phần số liệu | Sau khi tua |
|---|---|
| `as_of` | `D` |
| Việc có `created` sau `D` | bỏ ra (chưa ai biết có việc này) |
| Việc có `done` sau `D` | chưa xong: `status` `done` thành `doing`; bỏ `done`, `errors`, `delays`, `proof` |
| Việc khác | giữ nguyên, kể cả `cancelled`, `paused` và việc xong mà thiếu ngày xong (`DAT06`) |
| `periods` của `measures`, `feeds`, `person_measures` | bỏ kỳ có ngày cuối sau `D`; không còn kỳ nào thì coi như chưa có số (`DAT02`) |
| Số không ghi theo kỳ | giữ nguyên, `DAT07` |
| `reviews`, `targets`, `people`, `params` | giữ nguyên |

Luật §11.3 áp sau khi tua. Kỳ dở dang chưa tính: tua tới 15/6 thì kỳ `2027-06` chưa có số.

Nhãn kỳ và ngày cuối: `2027` (31/12), `2027-Q1` (31/3), `2027-03` (ngày cuối tháng), `2027-W05` (Chủ
nhật của tuần ISO), `2027-03-15`. Nhãn khác: kỳ đó giữ nguyên, `DAT07`.

`DAT07` có `ref` `{kind: measure, name[, period]}` và chỉ xuất hiện khi tua.

### 19.2 `demo.yaml`

Data demo của một bộ KPI: tệp số liệu như §11, đặt cạnh các tệp `.kpil` của bộ đó, tên `demo.yaml`.
Dùng để thử bộ KPI và trình bày, không phải số liệu thật. Nên:

- kể trọn kỳ, `as_of` là ngày cuối kỳ; việc xong nào cũng có ngày xong; số nào cũng ghi theo kỳ (tua
  tới ngày nào cũng không có `DAT07`);
- tự kể một cơ quan giả (`people` đủ chức danh mà các template chọn), không có tên người thật;
- có `unit_names` để chương trình nhúng hiện tên phòng.

### 19.3 `unit_names`

Khóa cấp tệp của số liệu, tuỳ chọn: mã phòng → tên đọc, vd `unit_names: {QL: "Phòng Quản lý"}`. Chỉ
để hiển thị, KPIL không dùng khi chấm.
