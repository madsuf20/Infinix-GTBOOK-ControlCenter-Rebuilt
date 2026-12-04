# Build release lalu bungkus jadi installer NSIS → dist\ControlCenter-<versi>-setup.exe
# Butuh: rustup (toolchain GNU), MSYS2 dengan paket mingw-w64-x86_64-nsis.
$ErrorActionPreference = "Continue"  # cargo menulis progres ke stderr
Set-Location $PSScriptRoot
$env:PATH = "$env:USERPROFILE\.cargo\bin;C:\msys64\mingw64\bin;$env:PATH"
$env:RUSTC = "$env:USERPROFILE\.cargo\bin\rustc.exe"

$version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value

cargo build --release
if ($LASTEXITCODE -ne 0) { throw "cargo build gagal" }

New-Item -ItemType Directory -Force dist | Out-Null
& C:\msys64\mingw64\bin\makensis.exe /V2 "/DVERSION=$version" installer\installer.nsi
if ($LASTEXITCODE -ne 0) { throw "makensis gagal" }

Get-Item "dist\ControlCenter-$version-setup.exe" | Select-Object Name, Length, LastWriteTime
