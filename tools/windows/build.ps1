#requires -Version 5.1
<#
.SYNOPSIS
  Build the tiny native Tetra Dev Launcher (Tetra.exe / Tetra-new.exe).

.DESCRIPTION
  Uses plain `rustc` directly - NO cargo, NO crates, NO network. The launcher only links
  Rust std plus Windows' built-in user32.dll (for the native error message box).

  The absolute path of the local Tetra repo is baked into the binary at compile time
  (as TETRA_DEFAULT_REPO_ROOT) so the desktop exe can be double-clicked from anywhere.
  It can always be overridden at run time with --root=<path> or the TETRA_REPO_ROOT env var.

.PARAMETER OutDir
  Where to write Tetra.exe and Tetra-new.exe. Default: tools\windows\bin.

.PARAMETER RepoRoot
  Tetra repo root to bake in. Default: the repo containing this script.

.PARAMETER Version
  Version string baked into the launcher and reported by --version. Default: 1.0.0.

.EXAMPLE
  pwsh -File tools\windows\build.ps1
  pwsh -File tools\windows\build.ps1 -OutDir .tools\launcher-build -RepoRoot E:\Dev\GitHub\Tetra
#>
[CmdletBinding()]
param(
    [string]$OutDir = '',
    [string]$RepoRoot = '',
    [string]$Version = '1.0.0'
)

$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot

if (-not $OutDir) { $OutDir = Join-Path $here 'bin' }
if (-not [System.IO.Path]::IsPathRooted($OutDir)) { $OutDir = Join-Path (Get-Location).Path $OutDir }
$OutDir = [System.IO.Path]::GetFullPath($OutDir)

if (-not $RepoRoot) { $RepoRoot = (Resolve-Path (Join-Path $here '..\..')).Path }
$RepoRoot = (Resolve-Path -LiteralPath $RepoRoot).Path

$source = Join-Path $here 'src\main.rs'
if (-not (Test-Path -LiteralPath $source -PathType Leaf)) { throw "Launcher source not found: $source" }

$rustcCmd = Get-Command rustc.exe -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $rustcCmd) {
    $fallback = Join-Path $env:USERPROFILE '.cargo\bin\rustc.exe'
    if (Test-Path -LiteralPath $fallback) {
        $rustcExe = $fallback
    } else {
        throw 'rustc.exe was not found. Install Rust (https://rustup.rs) and re-run this script.'
    }
} else {
    $rustcExe = $rustcCmd.Source
}

New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
$outExe = Join-Path $OutDir 'Tetra.exe'
$outNew = Join-Path $OutDir 'Tetra-new.exe'

# Compile-time configuration read by src\main.rs via option_env!.
$env:TETRA_DEFAULT_REPO_ROOT = $RepoRoot
$env:TETRA_LAUNCHER_VERSION = $Version

$rustcArgs = @(
    '--edition=2021',
    '-C', 'opt-level=s',
    '-C', 'lto=yes',
    '-C', 'codegen-units=1',
    '-C', 'panic=abort',
    '-C', 'strip=symbols',
    '-o', $outExe,
    $source
)

Write-Host "Building Tetra Dev Launcher $Version"
Write-Host "  rustc:    $rustcExe"
Write-Host "  source:   $source"
Write-Host "  repo root baked in: $RepoRoot"
Write-Host "  output:   $outExe"

& $rustcExe @rustcArgs
if ($LASTEXITCODE -ne 0) { throw "rustc failed with exit code $LASTEXITCODE" }
if (-not (Test-Path -LiteralPath $outExe -PathType Leaf)) { throw "rustc reported success but $outExe is missing" }

# Both desktop launchers are the same build; they behave identically.
Copy-Item -LiteralPath $outExe -Destination $outNew -Force

$exeItem = Get-Item -LiteralPath $outExe
$newItem = Get-Item -LiteralPath $outNew
$hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $outExe).Hash
Write-Host ''
Write-Host "Built  Tetra.exe      $($exeItem.Length) bytes  sha256=$hash"
Write-Host "Copied Tetra-new.exe  $($newItem.Length) bytes  (identical build)"
Write-Host ''
Write-Host 'Next: install on the desktop with tools\windows\install-desktop.ps1 (backup + replace).'
