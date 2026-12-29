<#
.SYNOPSIS
    Launches the compiled Rust Pomo Pomo.exe against an isolated test copy of
    your study.db, or against your live %APPDATA%\pomo-pomo database.
#>
[CmdletBinding()]
param(
    [switch]$UseLiveDb
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$Exe = Join-Path $RepoRoot "dist\Pomo Pomo.exe"
if (-not (Test-Path $Exe)) {
    $Exe = Join-Path $RepoRoot "target\release\Pomo Pomo.exe"
}
if (-not (Test-Path $Exe)) {
    throw "Release binary not found. Run .\scripts\build.ps1 -Release first."
}

$LiveDir = Join-Path $env:APPDATA "pomo-pomo"
$LiveDb = Join-Path $LiveDir "study.db"

if ($UseLiveDb) {
    Write-Host "Launching against live $LiveDir database..." -ForegroundColor Yellow
    Start-Process -FilePath $Exe
} else {
    $TestDbDir = Join-Path $RepoRoot "test-data"
    New-Item -ItemType Directory -Force -Path $TestDbDir | Out-Null
    if (Test-Path $LiveDb) {
        Copy-Item -Path $LiveDb -Destination (Join-Path $TestDbDir "study.db") -Force
    }
    Write-Host "Launching Pomo Pomo (Rust) using isolated copy in $TestDbDir ..." -ForegroundColor Cyan
    Start-Process -FilePath $Exe -ArgumentList "--db-dir `"$TestDbDir`""
}
