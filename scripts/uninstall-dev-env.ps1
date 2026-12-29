<#
.SYNOPSIS
    Completely removes the portable Rust + MinGW-w64 + NSIS toolchain and restores
    environment variables/PATH so the system matches its pre-install state.
#>
[CmdletBinding()]
param(
    [string]$InstallRoot = (Join-Path $env:LOCALAPPDATA "PomoPomoRustDev")
)

$ErrorActionPreference = "Stop"
$ManifestPath = Join-Path $InstallRoot "manifest.json"

Write-Host "=== Removing Pomo Pomo Rust Dev Environment ===" -ForegroundColor Cyan

if (Test-Path $ManifestPath) {
    try {
        $Manifest = Get-Content -Path $ManifestPath -Raw | ConvertFrom-Json
        if ($Manifest.addedUserPathEntries -and $Manifest.addedUserPathEntries.Count -gt 0) {
            $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
            if ($UserPath) {
                $Filtered = ($UserPath -split ";") | Where-Object {
                    $_ -ne "" -and ($Manifest.addedUserPathEntries -notcontains $_)
                }
                [Environment]::SetEnvironmentVariable("Path", ($Filtered -join ";"), [EnvironmentVariableTarget]::User)
            }
        }
        if ($Manifest.addedUserEnvVars) {
            foreach ($VarName in @($Manifest.addedUserEnvVars)) {
                if ($VarName -is [string] -and -not [string]::IsNullOrWhiteSpace($VarName)) {
                    [Environment]::SetEnvironmentVariable($VarName, [string]$null, [EnvironmentVariableTarget]::User)
                }
            }
        }
    } catch {
        Write-Warning "Could not parse manifest.json: $_"
    }
}

# Remove process-level overrides if active
Remove-Item Env:\RUSTUP_HOME -ErrorAction SilentlyContinue
Remove-Item Env:\CARGO_HOME -ErrorAction SilentlyContinue
Remove-Item Env:\CC_x86_64_pc_windows_gnu -ErrorAction SilentlyContinue
Remove-Item Env:\AR_x86_64_pc_windows_gnu -ErrorAction SilentlyContinue
Remove-Item Env:\CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER -ErrorAction SilentlyContinue

if (Test-Path $InstallRoot) {
    Write-Host "Deleting $InstallRoot ..." -ForegroundColor Yellow
    Remove-Item -Recurse -Force $InstallRoot
    Write-Host "Removed $InstallRoot cleanly." -ForegroundColor Green
} else {
    Write-Host "Install root $InstallRoot is already absent." -ForegroundColor Green
}

Write-Host "Verification: rustc/cargo/makensis commands on default PATH:" -ForegroundColor Cyan
$Remaining = Get-Command rustc, cargo, rustup, makensis -ErrorAction SilentlyContinue
if ($Remaining) {
    $Remaining | Select-Object Name, Source
} else {
    Write-Host "None found (system clean)." -ForegroundColor Green
}
