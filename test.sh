#!/bin/sh
# Chạy toàn bộ kiểm thử của cả hai bản cài đặt KPIL (go/ và rust/).
# Bước nào lỗi thì dừng, in rõ bước nào, mã thoát ≠ 0.
cd "$(dirname "$0")" || exit 1

step() {
	name="$1"; shift
	echo
	echo "=== [$name] $*"
	if ! "$@"; then
		echo
		echo "✗ LỖI ở bước: $name"
		exit 1
	fi
}

step "1/4 go vet" sh -c 'cd go && go vet ./...'
step "2/4 go test" sh -c 'cd go && go test -count=1 ./...'
step "3/4 cargo test" sh -c 'cd rust && cargo test --quiet'
step "4/4 so chéo Go ↔ Rust" sh -c 'cd rust && cargo test --quiet --test cross -- --ignored'
echo
echo "✓ TẤT CẢ ĐỀU QUA"
