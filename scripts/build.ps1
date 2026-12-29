<#
.SYNOPSIS
    Builds Pomo Pomo (Rust) and optionally packages Portable + Setup.exe release artifacts.
#>
[CmdletBinding()]
param(
    [switch]$Release,
    [switch]$Package,
    [string]$InstallRoot = (Join-Path $env:LOCALAPPDATA "PomoPomoRustDev")
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
. (Join-Path $PSScriptRoot "use-dev-env.ps1") -InstallRoot $InstallRoot

if ($Package) { $Release = $true }

Push-Location $RepoRoot
try {
    if ($Release) {
        & cargo build --release
        $BuiltExe = Join-Path $RepoRoot "target\release\pomo_pomo.exe"
        $PrettyExe = Join-Path $RepoRoot "target\release\Pomo Pomo.exe"
    } else {
        & cargo build
        $BuiltExe = Join-Path $RepoRoot "target\debug\pomo_pomo.exe"
        $PrettyExe = Join-Path $RepoRoot "target\debug\Pomo Pomo.exe"
    }
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build failed with exit code $LASTEXITCODE"
    }

    if (Test-Path $BuiltExe) {
        Copy-Item -Force $BuiltExe $PrettyExe
        Write-Host "Built: $PrettyExe" -ForegroundColor Green
    }

    if ($Package) {
        $CargoToml = Get-Content (Join-Path $RepoRoot "Cargo.toml") -Raw
        $Version = "3.0.0"
        if ($CargoToml -match 'version\s*=\s*"([^"]+)"') {
            $Version = $Matches[1]
        }

        $DistDir = Join-Path $RepoRoot "dist"
        New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

        $DistExe = Join-Path $DistDir "Pomo Pomo.exe"
        $PortableExe = Join-Path $DistDir "Pomo-Pomo-v$Version-Portable.exe"
        Copy-Item -Force $BuiltExe $DistExe
        Copy-Item -Force $BuiltExe $PortableExe

        $Makensis = Get-Command makensis.exe -ErrorAction SilentlyContinue
        if ($Makensis) {
            $Nsi = Join-Path $RepoRoot "build\setup.nsi"
            & $Makensis.Source "/DVERSION=$Version" $Nsi
            if ($LASTEXITCODE -ne 0) {
                throw "makensis failed with exit code $LASTEXITCODE"
            }
        } else {
            Write-Warning "makensis.exe not found; skipped Setup.exe generation."
        }

        Get-ChildItem $DistDir -File | ForEach-Object {
            $Hash = (Get-FileHash -Path $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
            Write-Host ("{0} ({1:N2} MB) SHA256: {2}" -f $_.Name, ($_.Length / 1MB), $Hash) -ForegroundColor Cyan
        }
    }
} finally {
    Pop-Location
}
