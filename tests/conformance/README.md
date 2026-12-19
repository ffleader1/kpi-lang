# Bộ kiểm thử tuân thủ KPIL

Mỗi thư mục `NNN-ten/` là một ca, **độc lập ngôn ngữ cài đặt**: bản Go (repo này) và bản Rust
(dashboard) cùng chạy các thư mục này. Đừng sửa tay — sửa `tools/gen_conformance.py` rồi chạy
`python3 tools/gen_conformance.py` để sinh lại.

```
NNN-ten/
  input.kpil        một hoặc nhiều tệp *.kpil: một gói, có thể kèm gói được import
  data.yaml         (tùy chọn) số liệu một kỳ — có tệp này thì chấm điểm
  expect.yaml       kết quả mong đợi
```

## expect.yaml

```yaml
desc: "Mô tả ngắn ý của ca"          # tùy chọn
params:                              # tùy chọn: tham số truyền từ ngoài (như --param)
  tuDanhGia: 40%
at: "2026-06-30"                     # (v6) tùy chọn: tua số liệu tới ngày này rồi chấm (SPEC §19)
diags:                               # chẩn đoán khi KIỂM TRA — phải khớp ĐÚNG tập này
  - error REF01@3:46                 # mức-độ MÃ[@dòng[:cột]]
  - warning USE01@2                  # không ghi cột = không so cột
  - error PAR02                      # không ghi vị trí = không so vị trí
data_diags:                          # chẩn đoán khi CHẤM (chỉ khi có data.yaml)
  - warning DAT03
data_refs:                           # (v3) ref của chẩn đoán khi chấm (SPEC §13.1)
  - DAT03 tasks                      # MÃ kind[:name[:field]]
  - DAT02 measure:soTruong:actual
scores:                              # tổng điểm theo chủ thể ("org" hoặc id người); null = không có điểm
  org: 0.75
  cv1: null
grades:                              # xếp loại
  org: Đạt
parts:                               # điểm part: "chủ-thể/part"
  org/b: 0.84
items:                               # KPI trong part: "chủ-thể/part/kpi" (kpi của gói chuẩn ghi "nd335.SoLuong")
  org/p/K: {value: 75, score: 0.75, level: 2}
```

Quy tắc so khớp:

- **Chẩn đoán**: mức độ (`error` `warning` `info`) và mã phải khớp; dòng, cột chỉ so khi có ghi.
  Tập phải khớp **đúng** — thiếu hay thừa một chẩn đoán đều là trượt. Dòng, cột đếm từ 1, cột đếm
  theo ký tự Unicode.
- **`data_refs`**: mỗi dòng phải có ít nhất một chẩn đoán khi chấm cùng mã mà `ref` khớp
  `kind`, và `name`, `field` khi có ghi. Không đòi khớp đúng tập (chẩn đoán không ghi ở đây vẫn được).
- **Số**: sai số tuyệt đối < 1e-6. Điểm là phân số (0.75 = 75%).
- `value` của KPI theo **đơn vị hiển thị** của KPI (`75` nghĩa là 75% với KPI tỷ lệ; `5` nghĩa là
  5 ngày với KPI `unit = day`).
- `level` đếm từ 1 (level thấp nhất của thang).
- Tham số: lấy `params:` trong `data.yaml` rồi ghi đè bằng `params:` của `expect.yaml`.
- Nếu còn lỗi cú pháp thì chỉ có chẩn đoán `SYN01`/`SYN02` (không kiểm tra ngữ nghĩa).

Bộ chạy tham chiếu: `conformance_test.go` (Go). Chạy: `go test -run TestConformance ./`.
