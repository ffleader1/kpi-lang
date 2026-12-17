module kpil

go 1.24.7

require (
	gopkg.in/yaml.v3 v3.0.1
	kpil/packages v0.0.0
)

// gói KPIL nhúng sẵn, dùng chung với bản Rust, nằm ở ../packages
replace kpil/packages => ../packages
