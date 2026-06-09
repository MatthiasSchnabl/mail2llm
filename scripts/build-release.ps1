#Requires -Version 5.1
<#
.SYNOPSIS
    Builds the mail2llm release binary on Windows.
#>
param(
    [switch]$SkipTests
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $RepoRoot

try {
    if (-not $SkipTests) {
        Write-Host "Running tests..." -ForegroundColor Cyan
        cargo test
        if ($LASTEXITCODE -ne 0) { throw "cargo test failed with exit code $LASTEXITCODE" }
    }

    Write-Host "Building release binary..." -ForegroundColor Cyan
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed with exit code $LASTEXITCODE" }

    $Binary = Join-Path $RepoRoot "target\release\mail2llm.exe"
    if (-not (Test-Path $Binary)) {
        throw "Expected binary not found: $Binary"
    }

    $SizeMb = [math]::Round((Get-Item $Binary).Length / 1MB, 2)
    Write-Host "OK: $Binary ($SizeMb MB)" -ForegroundColor Green
}
finally {
    Pop-Location
}
