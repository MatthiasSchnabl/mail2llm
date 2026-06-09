#Requires -Version 5.1
<#
.SYNOPSIS
    Installs mail2llm.exe to the current user's local Programs folder (no admin required).
#>
param(
    [string]$SourceExe = "",
    [string]$InstallDir = ""
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot

if ([string]::IsNullOrWhiteSpace($SourceExe)) {
    $SourceExe = Join-Path $RepoRoot "target\release\mail2llm.exe"
}
if ([string]::IsNullOrWhiteSpace($InstallDir)) {
    $InstallDir = Join-Path $env:LOCALAPPDATA "Programs\mail2llm"
}

$SourceExe = (Resolve-Path $SourceExe).Path
$TargetExe = Join-Path $InstallDir "mail2llm.exe"

if (-not (Test-Path $SourceExe)) {
    throw "Source binary not found: $SourceExe`nRun scripts\build-release.ps1 first."
}

New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
Copy-Item -Path $SourceExe -Destination $TargetExe -Force

Write-Host "Installed: $TargetExe" -ForegroundColor Green
Write-Host ""
Write-Host "Add to PATH (current user, persistent):" -ForegroundColor Cyan
Write-Host "  [Environment]::SetEnvironmentVariable('Path', [Environment]::GetEnvironmentVariable('Path', 'User') + ';$InstallDir', 'User')"
Write-Host ""
Write-Host "Or run directly:" -ForegroundColor Cyan
Write-Host "  & '$TargetExe' --help"
