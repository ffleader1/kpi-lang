module kpil

go 1.24.7

require (
	gopkg.in/yaml.v3 v3.0.1
	kpil/std v0.0.0
)

// thư viện chuẩn dùng chung với bản Rust, nằm ở ../std
replace kpil/std => ../std
