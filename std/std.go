// Package std nhúng thư viện chuẩn KPIL (*.kpil trong thư mục này) cho bản Go.
// Bản Rust đọc thẳng các tệp .kpil ở đây (rust/build.rs), không có bản sao thứ hai.
package std

import "embed"

//go:embed *.kpil
var FS embed.FS
