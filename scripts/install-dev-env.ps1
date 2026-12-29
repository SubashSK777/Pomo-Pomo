<#
.SYNOPSIS
    Installs the portable Rust + MinGW-w64 + NSIS toolchain needed to build
    Pomo Pomo v3.0.0 from source on Windows.

.DESCRIPTION
    Everything is installed into a single self-contained directory
    ($env:LOCALAPPDATA\PomoPomoRustDev by default) without modifying Windows
    Registry, Visual Studio, or global User/System PATH (unless -AddToUserPath
    is explicitly passed). Run scripts\uninstall-dev-env.ps1 to remove everything
    cleanly and restore the system to its original state.
#>
[CmdletBinding()]
param(
    [string]$InstallRoot = (Join-Path $env:LOCALAPPDATA "PomoPomoRustDev"),
    [switch]$AddToUserPath,
    [switch]$SkipNsis
)

$ErrorActionPreference = "Stop"

$WinLibsUrl = "https://github.com/brechtsanders/winlibs_mingw/releases/download/16.2.0posix-23.1.3-14.0.0-msvcrt-r3/winlibs-x86_64-posix-seh-gcc-16.2.0-mingw-w64msvcrt-14.0.0-r3.zip"
$WinLibsSha256 = "62af32ea58acdea1318ea5dd8eb7017eaee694dd40b269d52a59c769dcfefb82"
$RustupUrl = "https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe"
$NsisUrl = "https://sourceforge.net/projects/nsis/files/NSIS%203/3.13/nsis-3.13.zip/download"

$RustupHome = Join-Path $InstallRoot "rustup"
$CargoHome = Join-Path $InstallRoot "cargo"
$MingwHome = Join-Path $InstallRoot "mingw64"
$NsisHome = Join-Path $InstallRoot "nsis"
$TempDir = Join-Path $InstallRoot "tmp"
$ManifestPath = Join-Path $InstallRoot "manifest.json"

function Download-File {
    param([string]$Url, [string]$Dest)
    if (Get-Command curl.exe -ErrorAction SilentlyContinue) {
        & curl.exe -fL --retry 3 --progress-bar -o $Dest $Url
        if ($LASTEXITCODE -ne 0) {
            throw "curl.exe failed downloading $Url (exit code $LASTEXITCODE)"
        }
    } else {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        Invoke-WebRequest -Uri $Url -OutFile $Dest -UseBasicParsing
    }
}

Write-Host "=== Pomo Pomo Native Rust Dev Environment Installer ===" -ForegroundColor Cyan
Write-Host "Install root: $InstallRoot"

New-Item -ItemType Directory -Force -Path $InstallRoot, $RustupHome, $CargoHome, $TempDir | Out-Null

# 1. Install portable MinGW-w64 (WinLibs GCC MSVCRT)
$GccExe = Join-Path $MingwHome "bin\gcc.exe"
if (-not (Test-Path $GccExe)) {
    $WinLibsZip = Join-Path $TempDir "winlibs-msvcrt.zip"
    Write-Host "[1/4] Downloading portable MinGW-w64 (WinLibs GCC MSVCRT)..." -ForegroundColor Yellow
    Download-File -Url $WinLibsUrl -Dest $WinLibsZip

    Write-Host "      Verifying SHA-256 checksum..."
    $ActualHash = (Get-FileHash -Path $WinLibsZip -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($ActualHash -ne $WinLibsSha256) {
        throw "SHA-256 mismatch for WinLibs archive! Expected $WinLibsSha256, got $ActualHash"
    }

    Write-Host "      Extracting MinGW-w64 to $InstallRoot..."
    if (Get-Command tar.exe -ErrorAction SilentlyContinue) {
        & tar.exe -xf $WinLibsZip -C $InstallRoot
        if ($LASTEXITCODE -ne 0) {
            throw "tar.exe extraction failed with exit code $LASTEXITCODE"
        }
    } else {
        Expand-Archive -Path $WinLibsZip -DestinationPath $InstallRoot -Force
    }

    if (-not (Test-Path $GccExe)) {
        throw "Expected gcc.exe not found at $GccExe after extraction."
    }
    Remove-Item -Force $WinLibsZip -ErrorAction SilentlyContinue
} else {
    Write-Host "[1/4] Portable MinGW-w64 already present." -ForegroundColor Green
}

# 2. Install portable rustup + stable-x86_64-pc-windows-gnu
$CargoExe = Join-Path $CargoHome "bin\cargo.exe"
$RustcExe = Join-Path $CargoHome "bin\rustc.exe"
$env:RUSTUP_HOME = $RustupHome
$env:CARGO_HOME = $CargoHome

if (-not (Test-Path $CargoExe)) {
    $RustupInit = Join-Path $TempDir "rustup-init.exe"
    Write-Host "[2/4] Downloading rustup-init.exe..." -ForegroundColor Yellow
    Download-File -Url $RustupUrl -Dest $RustupInit

    Write-Host "      Installing Rust stable-x86_64-pc-windows-gnu (minimal profile, --no-modify-path)..."
    & $RustupInit -y --no-modify-path --profile minimal --default-toolchain stable-x86_64-pc-windows-gnu --default-host x86_64-pc-windows-gnu
    if ($LASTEXITCODE -ne 0) {
        throw "rustup-init.exe failed with exit code $LASTEXITCODE"
    }
    Remove-Item -Force $RustupInit -ErrorAction SilentlyContinue
} else {
    Write-Host "[2/4] Portable Rust toolchain already present." -ForegroundColor Green
}

# 3. Install portable NSIS 3.13 (optional for Setup.exe installer builds)
$MakensisExe = Join-Path $NsisHome "makensis.exe"
if (-not $SkipNsis -and -not (Test-Path $MakensisExe)) {
    $NsisZip = Join-Path $TempDir "nsis.zip"
    Write-Host "[3/4] Downloading portable NSIS 3.13..." -ForegroundColor Yellow
    Download-File -Url $NsisUrl -Dest $NsisZip
    New-Item -ItemType Directory -Force -Path $NsisHome | Out-Null
    & tar.exe -xf $NsisZip -C $NsisHome --strip-components=1
    Remove-Item -Force $NsisZip -ErrorAction SilentlyContinue
} elseif (Test-Path $MakensisExe) {
    Write-Host "[3/4] Portable NSIS already present." -ForegroundColor Green
} else {
    Write-Host "[3/4] Skipping NSIS (-SkipNsis)." -ForegroundColor Gray
}

# Clean up staging folder
Remove-Item -Recurse -Force $TempDir -ErrorAction SilentlyContinue

# 4. Optional User PATH registration
$AddedPathEntries = @()
if ($AddToUserPath) {
    Write-Host "[4/4] Adding toolchain bins to User PATH..." -ForegroundColor Yellow
    $CargoBin = Join-Path $CargoHome "bin"
    $MingwBin = Join-Path $MingwHome "bin"
    $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $Parts = @()
    if ($UserPath) { $Parts = $UserPath -split ";" | Where-Object { $_ -ne "" } }
    foreach ($Entry in @($CargoBin, $MingwBin, $NsisHome)) {
        if ((Test-Path $Entry) -and ($Parts -notcontains $Entry)) {
            $Parts += $Entry
            $AddedPathEntries += $Entry
        }
    }
    [Environment]::SetEnvironmentVariable("Path", ($Parts -join ";"), "User")
    [Environment]::SetEnvironmentVariable("RUSTUP_HOME", $RustupHome, "User")
    [Environment]::SetEnvironmentVariable("CARGO_HOME", $CargoHome, "User")
} else {
    Write-Host "[4/4] Skipping global PATH modification (clean isolated mode)." -ForegroundColor Green
}

$Manifest = @{
    installedAt = (Get-Date).ToString("o")
    installRoot = $InstallRoot
    rustupHome = $RustupHome
    cargoHome = $CargoHome
    mingwHome = $MingwHome
    nsisHome = $NsisHome
    addedUserPathEntries = $AddedPathEntries
    addedUserEnvVars = if ($AddToUserPath) { @("RUSTUP_HOME", "CARGO_HOME") } else { @() }
}
$Manifest | ConvertTo-Json -Depth 4 | Set-Content -Path $ManifestPath -Encoding UTF8

# Activate in current shell and verify versions
$env:PATH = "$(Join-Path $CargoHome 'bin');$(Join-Path $MingwHome 'bin');$NsisHome;$env:PATH"
Write-Host ""
Write-Host "Installed toolchain versions:" -ForegroundColor Cyan
& $RustcExe --version
& $CargoExe --version
& $GccExe --version | Select-Object -First 1
if (Test-Path $MakensisExe) {
    Write-Host ("makensis " + (& $MakensisExe /VERSION))
}
Write-Host ""
Write-Host "Done! Activate in any terminal with: . .\scripts\use-dev-env.ps1" -ForegroundColor Green
Write-Host "Build Portable + Setup.exe with:     .\scripts\build.ps1 -Release -Package" -ForegroundColor Green
Write-Host "To remove everything cleanly:        .\scripts\uninstall-dev-env.ps1" -ForegroundColor Green
