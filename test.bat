@echo off
rem Chay toan bo kiem thu cua ca hai ban cai dat KPIL (go\ va rust\).
rem Buoc nao loi thi dung, in ro buoc nao, ma thoat khac 0.
setlocal
chcp 65001 >nul
cd /d "%~dp0"

echo.
echo === [1/4 go vet] cd go ^&^& go vet ./...
pushd go
go vet ./...
if errorlevel 1 (popd & set "STEP=1/4 go vet" & goto :fail)

echo.
echo === [2/4 go test] cd go ^&^& go test -count=1 ./...
go test -count=1 ./...
if errorlevel 1 (popd & set "STEP=2/4 go test" & goto :fail)
popd

echo.
echo === [3/4 cargo test] cd rust ^&^& cargo test
pushd rust
cargo test --quiet
if errorlevel 1 (popd & set "STEP=3/4 cargo test" & goto :fail)

echo.
echo === [4/4 so cheo Go - Rust] cd rust ^&^& cargo test --test cross -- --ignored
cargo test --quiet --test cross -- --ignored
if errorlevel 1 (popd & set "STEP=4/4 so cheo Go - Rust" & goto :fail)
popd

echo.
echo OK: TAT CA DEU QUA
exit /b 0

:fail
echo.
echo LOI o buoc: %STEP%
exit /b 1
