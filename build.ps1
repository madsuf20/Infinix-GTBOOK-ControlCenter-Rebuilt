# Build release memakai toolchain rustup (GNU), bukan Rust MSVC standalone di PATH.
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$env:RUSTC = "$env:USERPROFILE\.cargo\bin\rustc.exe"
Set-Location $PSScriptRoot
cargo test
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo build --release
if ($LASTEXITCODE -eq 0) { Get-Item target\release\ControlCenter.exe | Select-Object FullName, Length }
