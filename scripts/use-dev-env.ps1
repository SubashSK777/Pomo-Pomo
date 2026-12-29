<#
.SYNOPSIS
    Activates the portable Rust + MinGW-w64 + NSIS toolchain in the current PowerShell session.
#>
[CmdletBinding()]
param(
    [string]$InstallRoot = (Join-Path $env:LOCALAPPDATA "PomoPomoRustDev")
)

$RustupHome = Join-Path $InstallRoot "rustup"
$CargoHome = Join-Path $InstallRoot "cargo"
$MingwHome = Join-Path $InstallRoot "mingw64"
$NsisHome = Join-Path $InstallRoot "nsis"

if (-not (Test-Path (Join-Path $CargoHome "bin\cargo.exe"))) {
    throw "Toolchain not found at $InstallRoot. Run .\scripts\install-dev-env.ps1 first."
}

$env:RUSTUP_HOME = $RustupHome
$env:CARGO_HOME = $CargoHome
$env:CC_x86_64_pc_windows_gnu = Join-Path $MingwHome "bin\gcc.exe"
$env:AR_x86_64_pc_windows_gnu = Join-Path $MingwHome "bin\ar.exe"
$env:WINDRES = Join-Path $MingwHome "bin\windres.exe"

$CargoBin = Join-Path $CargoHome "bin"
$MingwBin = Join-Path $MingwHome "bin"
$env:PATH = "$CargoBin;$MingwBin;$NsisHome;$env:PATH"

Write-Verbose "Activated Pomo Pomo Rust environment from $InstallRoot"
