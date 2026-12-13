# Quy tắc cho agent làm việc trong repo kpil

- Mọi tài liệu agent viết ra (brief, phân tích, kế hoạch, danh sách việc) phải lưu **thẳng vào repo trên máy**, trong `docs/`.
  **Không** lưu vào Project trên claude.ai: các agent chạy ở Project khác nhau và không đọc được tài liệu của nhau.
- Tài liệu chung với dashboard nằm ở `C:\Users\Admin\RustroverProjects\progress-tracking-dashboard\docs\`
  (ví dụ `kpi-2027-phan-tich.md`, `dashboard-2027-brief.md`).
- Đổi ngôn ngữ: sửa `spec/SPEC.md` → `tools/gen_conformance.py` → Go → Rust → `test.sh` (xem README).
