// Package packages nhúng các gói KPIL của thư mục này (<ten>/<ten>.kpil) cho bản Go.
// Bản Rust đọc thẳng các tệp ở đây (rust/build.rs), không có bản sao thứ hai.
//
// Đây là nội dung viết bằng KPIL, không phải một phần của ngôn ngữ. Việc nhúng chỉ để import kiểu
// cũ "kpil/<ten>" còn chạy; bộ KPI mới import "<ten>" và truyền kèm tệp.
package packages

import "embed"

//go:embed */*.kpil
var FS embed.FS
