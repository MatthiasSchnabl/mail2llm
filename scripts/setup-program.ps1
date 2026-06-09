#Requires -Version 5.1
<#
.SYNOPSIS
    Sets up mail2llm to run from the repository Program folder and adds it to PATH.

.DESCRIPTION
    - Copies mail2llm.exe to Program\
    - Creates Program\local_samples (input) and Program\local_out (output)
    - Sets MAIL2LLM_HOME for interactive defaults
    - Adds Program\ to the current user's PATH so "mail2llm" works in cmd.exe
#>
param(
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$ProgramDir = Join-Path $RepoRoot "Program"
$SourceExe = Join-Path $RepoRoot "target\release\mail2llm.exe"
$TargetExe = Join-Path $ProgramDir "mail2llm.exe"

Push-Location $RepoRoot
try {
    if (-not $SkipBuild) {
        & (Join-Path $PSScriptRoot "build-release.ps1")
    } elseif (-not (Test-Path $SourceExe)) {
        throw "Release binary missing: $SourceExe`nRun without -SkipBuild or execute scripts\build-release.ps1 first."
    }

    New-Item -ItemType Directory -Path $ProgramDir -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $ProgramDir "local_samples") -Force | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $ProgramDir "local_out") -Force | Out-Null

    Copy-Item -Path $SourceExe -Destination $TargetExe -Force

    [Environment]::SetEnvironmentVariable("MAIL2LLM_HOME", $ProgramDir, "User")
    $env:MAIL2LLM_HOME = $ProgramDir

    $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $seen = @{}
    $segments = [System.Collections.Generic.List[string]]::new()
    if ($userPath) {
        foreach ($entry in ($userPath -split ";")) {
            if (-not $entry) { continue }
            $normalized = $entry.TrimEnd("\")
            if ($seen.ContainsKey($normalized.ToLowerInvariant())) { continue }
            $seen[$normalized.ToLowerInvariant()] = $true
            $segments.Add($normalized)
        }
    }
    $programKey = $ProgramDir.TrimEnd("\").ToLowerInvariant()
    if (-not $seen.ContainsKey($programKey)) {
        $segments.Add($ProgramDir.TrimEnd("\"))
    }
    $newPath = ($segments -join ";").TrimEnd(";")
    [Environment]::SetEnvironmentVariable("Path", $newPath, "User")

    if ($env:Path -notlike "*$ProgramDir*") {
        $env:Path = "$env:Path;$ProgramDir"
    }

    Write-Host ""
    Write-Host "mail2llm Program-Ordner eingerichtet:" -ForegroundColor Green
    Write-Host "  Binary:  $TargetExe"
    Write-Host "  Input:   $(Join-Path $ProgramDir 'local_samples')"
    Write-Host "  Output:  $(Join-Path $ProgramDir 'local_out')"
    Write-Host "  HOME:    $ProgramDir (MAIL2LLM_HOME)"
    Write-Host ""
    Write-Host "In neuer cmd/PowerShell:" -ForegroundColor Cyan
    Write-Host "  mail2llm"
    Write-Host ""
    Write-Host "Batch-Beispiel:" -ForegroundColor Cyan
    Write-Host "  mail2llm --batch --input `"$ProgramDir\local_samples`" --output `"$ProgramDir\local_out`" --format md --recursive --overwrite replace"
    Write-Host ""
    Write-Host "Hinweis: Bestehende cmd-Fenster einmal schliessen und neu oeffnen, damit PATH wirkt." -ForegroundColor Yellow
}
finally {
    Pop-Location
}
