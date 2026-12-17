#requires -Version 5.1
<#
.SYNOPSIS
  Back up the old Tetra desktop entries, then install the new dev launchers and rebuild the
  Tetra Admin shortcut (optionally replacing the admin exe with a freshly built one).

.DESCRIPTION
  Only these explicitly authorized paths are modified:
    <Desktop>\Tetra.exe
    <Desktop>\Tetra-new.exe
    <Desktop>\Tetra Admin.lnk
    %LOCALAPPDATA%\TetraAdmin\TetraAdmin.exe   (only with -AdminExe)

  Everything else in the desktop folder and the admin folder (config.json, keys, known_hosts,
  icon, data\local_identity.txt, data\local_profile.json, other shortcuts) is never written.

  Before replacing, existing files are copied to <Repo>\.tools\desktop-backup-<timestamp>\ and a
  SHA256 manifest + pre-state snapshot are recorded. Re-running with the same -BackupDir is
  safe: an existing backup is verified rather than overwritten.

.PARAMETER BinDir
  Directory containing the built Tetra.exe / Tetra-new.exe. Default: tools\windows\bin.

.PARAMETER BackupDir
  Backup directory. Default: <Repo>\.tools\desktop-backup-<yyyyMMdd-HHmmss>.

.PARAMETER AdminExe
  Optional path to a freshly built tetra-admin.exe. When supplied, the existing
  %LOCALAPPDATA%\TetraAdmin\TetraAdmin.exe is backed up and replaced by this file.
  When omitted the existing admin exe is left untouched (only the shortcut is rebuilt).

.PARAMETER AdminDir
  Admin install dir. Default: %LOCALAPPDATA%\TetraAdmin.

.PARAMETER SkipDesktopLaunchers
  Do not replace desktop Tetra.exe / Tetra-new.exe.

.PARAMETER SkipAdminLink
  Do not recreate desktop Tetra Admin.lnk.

.PARAMETER SkipAdminExe
  Do not replace TetraAdmin.exe even if -AdminExe is supplied.

.EXAMPLE
  pwsh -File tools\windows\install-desktop.ps1
  pwsh -File tools\windows\install-desktop.ps1 -AdminExe .tools\desktop-admin-release-target\release\tetra-admin.exe
#>
[CmdletBinding()]
param(
    [string]$BinDir = '',
    [string]$BackupDir = '',
    [string]$AdminExe = '',
    [string]$AdminDir = '',
    [switch]$SkipDesktopLaunchers,
    [switch]$SkipAdminLink,
    [switch]$SkipAdminExe
)

$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$repoRoot = (Resolve-Path (Join-Path $here '..\..')).Path

if (-not $BinDir) { $BinDir = Join-Path $here 'bin' }
if (-not [System.IO.Path]::IsPathRooted($BinDir)) { $BinDir = Join-Path (Get-Location).Path $BinDir }
$BinDir = [System.IO.Path]::GetFullPath($BinDir)

$desktop = [Environment]::GetFolderPath('Desktop')
if (-not $desktop -or -not (Test-Path -LiteralPath $desktop -PathType Container)) {
    throw "Real desktop folder not found (Environment.GetFolderPath('Desktop')): '$desktop'"
}
if (-not $AdminDir) { $AdminDir = Join-Path $env:LOCALAPPDATA 'TetraAdmin' }
$AdminDir = [System.IO.Path]::GetFullPath($AdminDir)
if (-not (Test-Path -LiteralPath $AdminDir -PathType Container)) { throw "Admin directory not found: $AdminDir" }

if (-not $BackupDir) {
    $BackupDir = Join-Path $repoRoot ('.tools\desktop-backup-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
} elseif (-not [System.IO.Path]::IsPathRooted($BackupDir)) {
    $BackupDir = Join-Path $repoRoot $BackupDir
}
$BackupDir = [System.IO.Path]::GetFullPath($BackupDir)

$binTetra = Join-Path $BinDir 'Tetra.exe'
$binNew = Join-Path $BinDir 'Tetra-new.exe'
$desktopTetra = Join-Path $desktop 'Tetra.exe'
$desktopNew = Join-Path $desktop 'Tetra-new.exe'
$lnkPath = Join-Path $desktop 'Tetra Admin.lnk'
$adminExePath = Join-Path $AdminDir 'TetraAdmin.exe'
$adminIconPath = Join-Path $AdminDir 'tetra-icon.ico'

$doLaunchers = -not $SkipDesktopLaunchers
$doLink = -not $SkipAdminLink
$doAdminExe = (-not $SkipAdminExe) -and (-not [string]::IsNullOrWhiteSpace($AdminExe))

# ---- preconditions ----------------------------------------------------------------
if ($doLaunchers) {
    foreach ($p in @($binTetra, $binNew)) {
        if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { throw "Built launcher missing: $p (run tools\windows\build.ps1 first)" }
    }
    foreach ($p in @($desktopTetra, $desktopNew)) {
        if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { throw "Desktop target missing: $p" }
    }
}
if ($doLink) {
    if (-not (Test-Path -LiteralPath $adminExePath -PathType Leaf)) { throw "Admin exe missing (shortcut target would be broken): $adminExePath" }
    if (-not (Test-Path -LiteralPath $adminIconPath -PathType Leaf)) { throw "Admin icon missing: $adminIconPath" }
}
if ($doAdminExe) {
    if (-not [System.IO.Path]::IsPathRooted($AdminExe)) { $AdminExe = Join-Path (Get-Location).Path $AdminExe }
    $AdminExe = [System.IO.Path]::GetFullPath($AdminExe)
    if (-not (Test-Path -LiteralPath $AdminExe -PathType Leaf)) { throw "Fresh admin exe not found: $AdminExe" }
    if (-not (Test-Path -LiteralPath $adminExePath -PathType Leaf)) { throw "Existing admin exe missing: $adminExePath" }
}

$ws = New-Object -ComObject WScript.Shell

# ---- backup -----------------------------------------------------------------------
New-Item -ItemType Directory -Path $BackupDir -Force | Out-Null

function Get-Sha256([string]$Path) {
    return (Get-FileHash -Algorithm SHA256 -LiteralPath $Path).Hash
}

function Backup-Entry([string]$Source, [string]$Name) {
    $dest = Join-Path $BackupDir $Name
    if (-not (Test-Path -LiteralPath $dest -PathType Leaf)) {
        Copy-Item -LiteralPath $Source -Destination $dest
        Write-Host "Backed up: $Source -> $dest"
    } else {
        $hs = Get-Sha256 $Source
        $hd = Get-Sha256 $dest
        if ($hs -ne $hd) {
            throw "Backup already exists with different content: $dest`n  current: $hs`n  backup : $hd`nRefusing to overwrite an existing backup. Pass a new -BackupDir."
        }
        Write-Host "Backup already present and verified: $dest"
    }
    if ((Get-Sha256 $Source) -ne (Get-Sha256 $dest)) { throw "Backup verification failed for $dest" }
}

if ($doLaunchers) {
    Backup-Entry $desktopTetra 'Tetra.exe'
    Backup-Entry $desktopNew 'Tetra-new.exe'
}
if ($doLink) { Backup-Entry $lnkPath 'Tetra Admin.lnk' }
if ($doAdminExe) { Backup-Entry $adminExePath 'TetraAdmin.exe' }

$shaFile = Join-Path $BackupDir 'SHA256SUMS.txt'
$shaLines = @()
foreach ($n in @('Tetra.exe', 'Tetra-new.exe', 'Tetra Admin.lnk', 'TetraAdmin.exe')) {
    $f = Join-Path $BackupDir $n
    if (Test-Path -LiteralPath $f -PathType Leaf) { $shaLines += ("{0}  {1}" -f (Get-Sha256 $f), $n) }
}
$shaLines | Set-Content -LiteralPath $shaFile -Encoding ASCII

# Pre-state snapshot (only created the first time this backup directory is used).
$preStatePath = Join-Path $BackupDir 'pre-state.json'
if (-not (Test-Path -LiteralPath $preStatePath)) {
    $lnkInfo = $null
    if (Test-Path -LiteralPath $lnkPath -PathType Leaf) {
        $s = $ws.CreateShortcut($lnkPath)
        $lnkInfo = [ordered]@{
            target = $s.TargetPath; arguments = $s.Arguments; workingDirectory = $s.WorkingDirectory
            iconLocation = $s.IconLocation; description = $s.Description; windowStyle = $s.WindowStyle; hotkey = $s.Hotkey
        }
    }
    $files = @()
    foreach ($p in @($desktopTetra, $desktopNew, $lnkPath, $adminExePath)) {
        if (Test-Path -LiteralPath $p -PathType Leaf) {
            $files += [ordered]@{ path = $p; length = (Get-Item -LiteralPath $p).Length; sha256 = (Get-Sha256 $p) }
        }
    }
    $pre = [ordered]@{
        timestamp = (Get-Date -Format o)
        desktop = $desktop
        backup = $BackupDir
        shortcut = $lnkInfo
        files = $files
        desktopListing = @(Get-ChildItem -LiteralPath $desktop -Force | ForEach-Object { [ordered]@{ name = $_.Name; length = $_.Length; lastWriteTimeUtc = $_.LastWriteTimeUtc.ToString('o') } })
        adminDirListing = @(Get-ChildItem -LiteralPath $AdminDir -Force | ForEach-Object {
            $h = $null
            if (-not $_.PSIsContainer) { $h = Get-Sha256 $_.FullName }
            [ordered]@{ name = $_.Name; length = $_.Length; sha256 = $h }
        })
    }
    $pre | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $preStatePath -Encoding UTF8
    Write-Host "Recorded pre-state: $preStatePath"
}

# ---- replace desktop launchers ----------------------------------------------------
if ($doLaunchers) {
    foreach ($pair in @(@($binTetra, $desktopTetra, 'Tetra.exe'), @($binNew, $desktopNew, 'Tetra-new.exe'))) {
        $src = $pair[0]; $dst = $pair[1]; $name = $pair[2]
        Copy-Item -LiteralPath $src -Destination $dst -Force
        $hs = Get-Sha256 $src; $hd = Get-Sha256 $dst
        if ($hs -ne $hd) { throw "Hash mismatch after replacing ${name}: expected $hs got $hd" }
        Write-Host "Replaced desktop ${name}: $((Get-Item -LiteralPath $dst).Length) bytes sha256=$hd"
    }
}

# ---- recreate the admin shortcut --------------------------------------------------
if ($doLink) {
    $restoreFrom = Join-Path $BackupDir 'Tetra Admin.lnk'
    try {
        if (Test-Path -LiteralPath $lnkPath) { Remove-Item -LiteralPath $lnkPath -Force }
        $sc = $ws.CreateShortcut($lnkPath)
        $sc.TargetPath = $adminExePath
        $sc.Arguments = ''
        $sc.WorkingDirectory = $AdminDir
        $sc.IconLocation = ($adminIconPath + ',0')
        $sc.Description = 'Tetra Private Device-Bound Admin Console'
        $sc.WindowStyle = 1
        $sc.Hotkey = ''
        $sc.Save()
        if (-not (Test-Path -LiteralPath $lnkPath -PathType Leaf)) { throw 'Shortcut was not created' }
    } catch {
        if (Test-Path -LiteralPath $restoreFrom -PathType Leaf) {
            Copy-Item -LiteralPath $restoreFrom -Destination $lnkPath -Force
            Write-Host "Restored original Tetra Admin.lnk from backup after failure."
        }
        throw
    }
    Write-Host "Recreated shortcut: $lnkPath"
}

# ---- optionally replace admin exe -------------------------------------------------
if ($doAdminExe) {
    $srcHash = Get-Sha256 $AdminExe
    $oldHash = Get-Sha256 $adminExePath
    Copy-Item -LiteralPath $AdminExe -Destination $adminExePath -Force
    $newHash = Get-Sha256 $adminExePath
    if ($newHash -ne $srcHash) { throw "Hash mismatch after replacing TetraAdmin.exe: expected $srcHash got $newHash" }
    Write-Host "Replaced admin exe: $adminExePath"
    Write-Host "  old sha256=$oldHash"
    Write-Host "  new sha256=$newHash ($((Get-Item -LiteralPath $adminExePath).Length) bytes)"
}

# ---- verification -----------------------------------------------------------------
$problems = @()
Write-Host ''
Write-Host '--- verification ---'
foreach ($p in @($desktopTetra, $desktopNew)) {
    if (Test-Path -LiteralPath $p -PathType Leaf) {
        $item = Get-Item -LiteralPath $p
        Write-Host ("{0}  {1} bytes  sha256={2}  {3}" -f $item.Name, $item.Length, (Get-Sha256 $p), $p)
        if ($item.Length -gt 2MB) { $problems += "$($item.Name) is unexpectedly large ($($item.Length) bytes); not the small launcher?" }
    } else { $problems += "Missing desktop launcher: $p" }
}
if (Test-Path -LiteralPath $lnkPath -PathType Leaf) {
    $chk = $ws.CreateShortcut($lnkPath)
    Write-Host "Shortcut: $lnkPath"
    Write-Host "  TargetPath       = $($chk.TargetPath)"
    Write-Host "  Arguments        = '$($chk.Arguments)'"
    Write-Host "  WorkingDirectory = $($chk.WorkingDirectory)"
    Write-Host "  IconLocation     = $($chk.IconLocation)"
    Write-Host "  Description      = $($chk.Description)"
    Write-Host "  WindowStyle      = $($chk.WindowStyle)"
    if (-not (Test-Path -LiteralPath $chk.TargetPath -PathType Leaf)) { $problems += "Shortcut target missing: $($chk.TargetPath)" }
    if ($chk.WorkingDirectory -ne $AdminDir) { $problems += "Shortcut working dir '$($chk.WorkingDirectory)' != '$AdminDir'" }
    $iconFile = ($chk.IconLocation -replace ',\s*-?\d+\s*$', '')
    if (-not (Test-Path -LiteralPath $iconFile -PathType Leaf)) { $problems += "Shortcut icon missing: $iconFile" }
    if ($chk.TargetPath -ne $adminExePath) { $problems += "Shortcut target '$($chk.TargetPath)' != '$adminExePath'" }
    Write-Host ("Shortcut file: {0} bytes sha256={1}" -f (Get-Item -LiteralPath $lnkPath).Length, (Get-Sha256 $lnkPath))
} else { $problems += "Missing shortcut: $lnkPath" }

if (Test-Path -LiteralPath $adminExePath -PathType Leaf) {
    Write-Host ("Admin exe: {0} bytes sha256={1}  {2}" -f (Get-Item -LiteralPath $adminExePath).Length, (Get-Sha256 $adminExePath), $adminExePath)
}

if ($problems.Count -gt 0) {
    Write-Host ''
    Write-Host 'VERIFICATION FAILED:'
    foreach ($pr in $problems) { Write-Host "  - $pr" }
    throw 'Desktop installation verification failed; see above.'
}

Write-Host ''
Write-Host 'Desktop entries installed and verified.'
Write-Host "Backup: $BackupDir"
Write-Host 'Next checks:'
Write-Host '  pwsh -File tools\windows\test-launcher.ps1                 # --check + isolated spawn/reuse smoke'
Write-Host '  & "C:\Users\<you>\AppData\Local\TetraAdmin\TetraAdmin.exe" --smoke-test <out.json>'
