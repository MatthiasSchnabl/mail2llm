#Requires -Version 5.1
<#
.SYNOPSIS
    Packages mail2llm for Windows distribution as a ZIP archive.
#>
param(
    [string]$Version = "",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $RepoRoot

try {
    if ([string]::IsNullOrWhiteSpace($Version)) {
        $CargoToml = Get-Content "Cargo.toml" -Raw
        if ($CargoToml -match 'version\s*=\s*"([^"]+)"') {
            $Version = $Matches[1]
        } else {
            throw "Could not read version from Cargo.toml"
        }
    }

    if (-not $SkipBuild) {
        & (Join-Path $PSScriptRoot "build-release.ps1") -SkipTests
    }

    $Binary = Join-Path $RepoRoot "target\release\mail2llm.exe"
    if (-not (Test-Path $Binary)) {
        throw "Release binary missing. Run scripts\build-release.ps1 first."
    }

    $DistDir = Join-Path $RepoRoot "dist"
    $StageDir = Join-Path $DistDir "mail2llm-v$Version-windows-x86_64"
    $ZipPath = Join-Path $DistDir "mail2llm-v$Version-windows-x86_64.zip"

    if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
    New-Item -ItemType Directory -Path $StageDir -Force | Out-Null

    Copy-Item $Binary (Join-Path $StageDir "mail2llm.exe")
    Copy-Item (Join-Path $RepoRoot "README.md") $StageDir

    $QuickStart = @"
mail2llm v$Version (Windows x86_64)
=====================================

Convert .eml and .msg mail files to Markdown and HTML.

Quick start (PowerShell)
------------------------
.\mail2llm.exe --batch `
  --input .\mails --output .\out `
  --format md --recursive `
  --assets --manifest --overwrite replace

Install to user PATH (optional)
-------------------------------
From the repository root:
  .\scripts\install-windows.ps1 -SourceExe .\mail2llm.exe

License: MIT OR Apache-2.0 (see repository README.md)
"@
    Set-Content -Path (Join-Path $StageDir "QUICKSTART.txt") -Value $QuickStart -Encoding UTF8

    if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
    Compress-Archive -Path (Join-Path $StageDir "*") -DestinationPath $ZipPath -Force

    Write-Host "OK: $ZipPath" -ForegroundColor Green
}
finally {
    Pop-Location
}
