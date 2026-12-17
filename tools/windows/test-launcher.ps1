#requires -Version 5.1
<#
.SYNOPSIS
  Safe automated tests for the Tetra Dev Launcher (no interactive Godot window, no live-server touch).

.DESCRIPTION
  1. --check against the live port (default 8080): validates paths + endpoint; if a healthy
     gateway answers, the report must say action=reuse-server. Nothing on that port is started,
     stopped or modified.
  2. --check on a free override port with an isolated --data-dir: must report
     action=would-start-server and leave no listener behind.
  3. Real spawn smoke on the override port + isolated temp DB/logs:
       launcher -> starts target\debug\tetra-server.exe detached -> waits for
       /api/godot/bootstrap -> launches real Godot 4.8 with --headless --quit-after=N
     Checks the server + client logs (Welcome received / World ready / Shutdown), then runs a
     second launcher invocation (--no-client) to prove it REUSES the healthy server instead of
     spawning another. Finally stops ONLY the test server PID recorded by the launcher, after
     verifying its command line, and checks the live port gateway is still healthy.

  Interactive desktop/mouse are never used: the client runs with Godot's --headless engine
  flag and --no-mouse-capture. Evidence (reports, logs, temp DB) is kept under
  .tools\desktop-launcher-test-<timestamp>\.

.PARAMETER Launcher
  Launcher exe to test. Default: tools\windows\bin\Tetra.exe.

.PARAMETER LivePort
  Port of the existing dev server to probe read-only. Default: 8080.

.PARAMETER TestPort
  Free override port used for the spawn/reuse smoke. Default: 18089. Must not be in use.

.PARAMETER QuitAfter
  Seconds after which the headless Godot test client exits. Default: 12.

.PARAMETER EvidenceDir
  Where to keep reports/logs. Default: <repo>\.tools\desktop-launcher-test-<timestamp>.

.EXAMPLE
  pwsh -File tools\windows\test-launcher.ps1
#>
[CmdletBinding()]
param(
    [string]$Launcher = '',
    [int]$LivePort = 8080,
    [int]$TestPort = 18089,
    [int]$QuitAfter = 12,
    [switch]$SkipLiveCheck,
    [switch]$SkipSpawnTest,
    [string]$EvidenceDir = ''
)

$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$repoRoot = (Resolve-Path (Join-Path $here '..\..')).Path

if (-not $Launcher) { $Launcher = Join-Path $here 'bin\Tetra.exe' }
if (-not [System.IO.Path]::IsPathRooted($Launcher)) { $Launcher = Join-Path (Get-Location).Path $Launcher }
$Launcher = [System.IO.Path]::GetFullPath($Launcher)
if (-not (Test-Path -LiteralPath $Launcher -PathType Leaf)) { throw "Launcher not found: $Launcher (run tools\windows\build.ps1 first)" }

if (-not $EvidenceDir) { $EvidenceDir = Join-Path $repoRoot ('.tools\desktop-launcher-test-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
elseif (-not [System.IO.Path]::IsPathRooted($EvidenceDir)) { $EvidenceDir = Join-Path $repoRoot $EvidenceDir }
$EvidenceDir = [System.IO.Path]::GetFullPath($EvidenceDir)
New-Item -ItemType Directory -Path $EvidenceDir -Force | Out-Null

$script:Failures = New-Object System.Collections.Generic.List[string]
$script:Passes = New-Object System.Collections.Generic.List[string]
function Pass([string]$Message) { $script:Passes.Add($Message); Write-Host "[PASS] $Message" }
function Fail([string]$Message) { $script:Failures.Add($Message); Write-Host "[FAIL] $Message" }

function Get-Sha256([string]$Path) { return (Get-FileHash -Algorithm SHA256 -LiteralPath $Path).Hash }

function Test-PortOpen([int]$Port) {
    $client = New-Object System.Net.Sockets.TcpClient
    try {
        $iar = $client.BeginConnect('127.0.0.1', $Port, $null, $null)
        if (-not $iar.AsyncWaitHandle.WaitOne(500)) { return $false }
        $client.EndConnect($iar)
        return $true
    } catch {
        return $false
    } finally {
        $client.Close()
    }
}

function ConvertTo-ArgString([string[]]$ArgList) {
    $parts = foreach ($a in $ArgList) {
        if ($a -match '[\s"]') { '"' + ($a -replace '"', '\"') + '"' } else { $a }
    }
    return ($parts -join ' ')
}

function Invoke-Launcher {
    param([string]$Label, [string[]]$ArgList)
    $stdout = Join-Path $EvidenceDir "$Label.stdout.txt"
    $stderr = Join-Path $EvidenceDir "$Label.stderr.txt"
    $argString = ConvertTo-ArgString $ArgList
    # Do NOT use `Start-Process -Wait` here: on Windows it also waits for descendant processes,
    # and a real launch detaches the dev server (which keeps running by design) plus Godot.
    # Redirecting to FILES (not .NET pipes) also avoids the detached server inheriting the
    # launcher's stdout/stderr pipe handles and keeping them open. We only wait for the
    # launcher exe itself via Process.WaitForExit(ms).
    $p = Start-Process -FilePath $Launcher -ArgumentList $argString -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    if (-not $p.WaitForExit(180000)) {
        try { $p.Kill() } catch { }
        throw "Launcher '$Label' did not exit within 180s"
    }
    return [pscustomobject]@{
        ExitCode = $p.ExitCode
        ArgString = $argString
        StdOutPath = $stdout
        StdErrPath = $stderr
    }
}

function Wait-ForFileText {
    param([string]$Path, [string]$Pattern, [int]$TimeoutSeconds = 25)
    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    do {
        if (Test-Path -LiteralPath $Path -PathType Leaf) {
            $raw = Get-Content -LiteralPath $Path -Raw -ErrorAction SilentlyContinue
            if ($raw -and $raw -match $Pattern) { return $true }
        }
        Start-Sleep -Milliseconds 300
    } while ((Get-Date) -lt $deadline)
    return $false
}

Write-Host "Tetra Dev Launcher tests"
Write-Host "  launcher : $Launcher"
Write-Host "  sha256   : $(Get-Sha256 $Launcher) ($((Get-Item -LiteralPath $Launcher).Length) bytes)"
Write-Host "  evidence : $EvidenceDir"
Write-Host ''

# ----------------------------------------------------------------------------------
# 1. --check against the live port (read-only probe; never launches anything there)
# ----------------------------------------------------------------------------------
$liveWasUp = $false
if (-not $SkipLiveCheck) {
    Write-Host '--- 1. --check against live port ---'
    $report = Join-Path $EvidenceDir 'check-live.report.txt'
    $r = Invoke-Launcher -Label 'check-live' -ArgList @('--check', "--check-out=$report")
    if ($r.ExitCode -eq 0) { Pass "live --check exited 0" } else { Fail "live --check exited $($r.ExitCode) (see $report)" }
    if (Test-Path -LiteralPath $report -PathType Leaf) {
        $txt = Get-Content -LiteralPath $report -Raw
        if ($txt -match 'result=OK') { Pass "live --check report result=OK" } else { Fail 'live --check report did not say result=OK' }
        $action = ''
        if ($txt -match 'action=(\S+)') { $action = $Matches[1] }
        if ($action -eq 'reuse-server') {
            $liveWasUp = $true
            Pass "live port $LivePort has a healthy gateway and would be reused (action=reuse-server)"
        } elseif ($action -eq 'would-start-server') {
            Pass "live port $LivePort is currently free; --check would start the server (action=would-start-server; nothing started by check)"
        } else {
            Fail "live --check unexpected action '$action'"
        }
        if ($txt -match 'gateway_probe=([^\r\n]+)') { Write-Host "       gateway_probe: $($Matches[1])" }
    } else {
        Fail "live --check report missing: $report"
    }
    Write-Host ''
}

# ----------------------------------------------------------------------------------
# 2. --check on a free override port with isolated data dir
# ----------------------------------------------------------------------------------
$testData = Join-Path $EvidenceDir 'data'
$canSpawn = $true
if ($SkipSpawnTest) { $canSpawn = $false }
if (Test-PortOpen $TestPort) {
    Fail "test port $TestPort is already in use; pass a different -TestPort"
    $canSpawn = $false
}
if (-not $SkipSpawnTest) {
    Write-Host "--- 2. --check on override port $TestPort (isolated data dir) ---"
    $report = Join-Path $EvidenceDir 'check-free-port.report.txt'
    $r = Invoke-Launcher -Label 'check-free-port' -ArgList @('--check', "--port=$TestPort", "--data-dir=$testData", '--name=LauncherSmoke', '--headless', '--no-mouse-capture', "--quit-after=$QuitAfter", "--check-out=$report")
    if ($r.ExitCode -eq 0) { Pass "free-port --check exited 0" } else { Fail "free-port --check exited $($r.ExitCode) (see $report)" }
    if (Test-Path -LiteralPath $report -PathType Leaf) {
        $txt = Get-Content -LiteralPath $report -Raw
        if ($txt -match 'result=OK') { Pass 'free-port --check report result=OK' } else { Fail 'free-port --check report did not say result=OK' }
        if ($txt -match 'action=would-start-server') { Pass 'free-port --check action=would-start-server' } else { Fail 'free-port --check did not report action=would-start-server' }
        if ($txt -match 'port_bind_test=available') { Pass "free-port --check verified port $TestPort is bindable" } else { Fail 'free-port --check did not verify port bindability' }
    } else {
        Fail "free-port --check report missing: $report"
    }
    if (Test-PortOpen $TestPort) { Fail "free-port --check left a listener on $TestPort" } else { Pass 'free-port --check did not start anything (no listener)' }
    Write-Host ''
}

# ----------------------------------------------------------------------------------
# 3. Real spawn + headless Godot + reuse smoke on the override port
# ----------------------------------------------------------------------------------
$serverPid = 0
$godotPid = 0
if ($canSpawn) {
    try {
        Write-Host "--- 3. spawn smoke: launch -> server -> headless Godot on port $TestPort ---"
        $r = Invoke-Launcher -Label 'launch-headless' -ArgList @("--port=$TestPort", "--data-dir=$testData", '--name=LauncherSmoke', '--headless', '--no-mouse-capture', "--quit-after=$QuitAfter", '--timeout=60', '--no-message-box')
        if ($r.ExitCode -eq 0) { Pass 'launcher exited 0 after starting server + launching headless Godot' } else { Fail "launcher exited $($r.ExitCode) (see $testData\dev-launcher.log)" }

        $llog = ''
        $llogPath = Join-Path $testData 'dev-launcher.log'
        if (Test-Path -LiteralPath $llogPath -PathType Leaf) { $llog = Get-Content -LiteralPath $llogPath -Raw }

        if ($llog -match 'spawned dev server pid=(\d+)') {
            $serverPid = [int]$Matches[1]
            Pass "launcher spawned dev server pid=$serverPid"
        } else { Fail 'launcher log has no spawned dev server pid' }
        if ($llog -match 'dev server ready:') { Pass 'launcher observed gateway ready' } else { Fail 'launcher log has no "dev server ready"' }
        if ($llog -match 'launched Godot pid=(\d+)') {
            $godotPid = [int]$Matches[1]
            Pass "launcher spawned headless Godot pid=$godotPid"
        } else { Fail 'launcher log has no launched Godot pid' }

        $serverOut = Join-Path $testData 'dev-server.stdout.log'
        $serverErr = Join-Path $testData 'dev-server.stderr.log'
        $serverLogText = ''
        foreach ($p in @($serverOut, $serverErr)) {
            if (Test-Path -LiteralPath $p -PathType Leaf) { $serverLogText += (Get-Content -LiteralPath $p -Raw) }
        }
        if ($serverLogText -match [regex]::Escape("starting public listener on 127.0.0.1:$TestPort")) {
            Pass "dev server log confirms listener on 127.0.0.1:$TestPort"
        } else {
            Fail "dev server log did not confirm listener on 127.0.0.1:$TestPort"
        }

        $eventLog = Join-Path $testData 'godot-dev.log'
        if (Wait-ForFileText -Path $eventLog -Pattern 'WebSocket open' -TimeoutSeconds 25) { Pass 'headless Godot opened the WebSocket' } else { Fail 'headless Godot did not log WebSocket open' }
        if (Wait-ForFileText -Path $eventLog -Pattern 'Welcome received' -TimeoutSeconds 10) { Pass 'headless Godot received Welcome from the launcher-spawned server' } else { Fail 'headless Godot did not log Welcome received' }
        if (Wait-ForFileText -Path $eventLog -Pattern 'World ready' -TimeoutSeconds 20) { Pass 'headless Godot reached World ready' } else { Fail 'headless Godot did not log World ready' }
        if (Test-Path -LiteralPath $eventLog -PathType Leaf) {
            $ev = Get-Content -LiteralPath $eventLog -Raw
            if ($ev -match 'name=LauncherSmoke') { Pass 'client connected with overridden handle LauncherSmoke' } else { Fail 'client log does not show handle LauncherSmoke' }
            if ($ev -match [regex]::Escape("ws://127.0.0.1:$TestPort/ws")) { Pass "client connected to overridden ws://127.0.0.1:$TestPort/ws" } else { Fail 'client log does not show overridden ws URL' }
        }

        # Reuse check: a second launcher invocation must reuse the healthy gateway, not spawn another.
        Write-Host '--- 4. reuse smoke: second invocation with --no-client ---'
        $r2 = Invoke-Launcher -Label 'reuse-no-client' -ArgList @("--port=$TestPort", "--data-dir=$testData", '--no-client', '--no-message-box')
        if ($r2.ExitCode -eq 0) { Pass 'second invocation (--no-client) exited 0' } else { Fail "second invocation (--no-client) exited $($r2.ExitCode)" }
        $llog2 = if (Test-Path -LiteralPath $llogPath -PathType Leaf) { Get-Content -LiteralPath $llogPath -Raw } else { '' }
        if ($llog2 -match 'reusing healthy Tetra dev gateway') { Pass 'second invocation reused the healthy gateway' } else { Fail 'second invocation did not log gateway reuse' }
        if ($llog2 -match '--no-client: server is ready') { Pass '--no-client stopped after ensuring the server (no Godot launched)' } else { Fail '--no-client did not take its early-exit path' }
        $spawnCount = ([regex]::Matches($llog2, 'spawned dev server pid=')).Count
        if ($spawnCount -eq 1) { Pass 'only one server was spawned across both invocations' } else { Fail "expected exactly 1 spawned server across both invocations, found $spawnCount" }
        if ($serverPid -gt 0 -and (Get-Process -Id $serverPid -ErrorAction SilentlyContinue)) { Pass "original test server pid=$serverPid is still alive and was reused" } else { Fail "original test server pid=$serverPid is not alive after reuse" }

        # Let the headless client exit on its own via --quit-after.
        Write-Host '--- 5. headless client self-exit ---'
        if ($godotPid -gt 0) {
            $deadline = (Get-Date).AddSeconds($QuitAfter + 30)
            while ((Get-Process -Id $godotPid -ErrorAction SilentlyContinue) -and ((Get-Date) -lt $deadline)) { Start-Sleep -Milliseconds 300 }
            if (Get-Process -Id $godotPid -ErrorAction SilentlyContinue) {
                $cim = Get-CimInstance Win32_Process -Filter "ProcessId=$godotPid" -ErrorAction SilentlyContinue
                Fail "headless Godot pid=$godotPid did not exit within $($QuitAfter + 30)s"
                if ($cim -and $cim.CommandLine -match '--name=LauncherSmoke' -and $cim.CommandLine -match 'Godot_v4\.8') {
                    Stop-Process -Id $godotPid -Force -ErrorAction SilentlyContinue
                    Write-Host "       stopped only the verified test Godot pid=$godotPid"
                }
            } else {
                Pass "headless Godot pid=$godotPid exited after --quit-after=$QuitAfter"
            }
        }
        if (Wait-ForFileText -Path $eventLog -Pattern 'Shutdown:' -TimeoutSeconds 8) { Pass 'client log shows clean Shutdown:' } else { Fail 'client log has no Shutdown: line' }
    } finally {
        Write-Host ''
        Write-Host '--- cleanup: stop only the test server ---'
        if ($serverPid -gt 0) {
            $cim = Get-CimInstance Win32_Process -Filter "ProcessId=$serverPid" -ErrorAction SilentlyContinue
            if ($cim) {
                $cmd = [string]$cim.CommandLine
                if ($cim.Name -eq 'tetra-server.exe' -and $cmd -match [regex]::Escape((Join-Path $repoRoot 'target\debug\tetra-server.exe'))) {
                    Stop-Process -Id $serverPid -Force
                    $deadline = (Get-Date).AddSeconds(10)
                    while ((Test-PortOpen $TestPort) -and ((Get-Date) -lt $deadline)) { Start-Sleep -Milliseconds 250 }
                    if (Test-PortOpen $TestPort) { Fail "test server pid=$serverPid was stopped but port $TestPort still answers" } else { Pass "stopped only test server pid=$serverPid (port $TestPort closed)" }
                } else {
                    Fail "refusing to stop pid=${serverPid}: unexpected process '$($cim.Name)' / '$cmd'"
                }
            } else {
                Pass "test server pid=$serverPid already exited"
            }
        } else {
            Write-Host '       no test server pid recorded; nothing to stop'
        }
    }
    Write-Host ''
}

# ----------------------------------------------------------------------------------
# 6. live gateway still healthy/untouched
# ----------------------------------------------------------------------------------
if (-not $SkipLiveCheck) {
    Write-Host '--- 6. live port untouched ---'
    $tcp = New-Object System.Net.Sockets.TcpClient
    $up = $false
    try {
        $iar = $tcp.BeginConnect('127.0.0.1', $LivePort, $null, $null)
        if ($iar.AsyncWaitHandle.WaitOne(700)) { $tcp.EndConnect($iar); $up = $true }
    } catch { $up = $false } finally { $tcp.Close() }
    if ($liveWasUp) {
        if ($up) { Pass "live port $LivePort is still up after tests (never touched)" } else { Fail "live port $LivePort was up before tests but is down after tests" }
    } else {
        Write-Host "       live port $LivePort was not serving before tests; nothing to compare"
    }
    Write-Host ''
}

# ----------------------------------------------------------------------------------
# summary
# ----------------------------------------------------------------------------------
$summary = New-Object System.Collections.Generic.List[string]
$summary.Add("Tetra Dev Launcher test run")
$summary.Add("timestamp=$(Get-Date -Format o)")
$summary.Add("launcher=$Launcher")
$summary.Add("launcher_sha256=$(Get-Sha256 $Launcher)")
$summary.Add("launcher_bytes=$((Get-Item -LiteralPath $Launcher).Length)")
$summary.Add("live_port=$LivePort live_was_up=$liveWasUp")
$summary.Add("test_port=$TestPort")
$summary.Add("evidence_dir=$EvidenceDir")
$summary.Add("passes=$($script:Passes.Count) failures=$($script:Failures.Count)")
foreach ($p in $script:Passes) { $summary.Add("PASS $p") }
foreach ($f in $script:Failures) { $summary.Add("FAIL $f") }
$summary.Add("result=$(if ($script:Failures.Count -eq 0) { 'PASS' } else { 'FAIL' })")
$summaryPath = Join-Path $EvidenceDir 'summary.txt'
$summary | Set-Content -LiteralPath $summaryPath -Encoding UTF8

Write-Host '================ summary ================'
Write-Host "passes=$($script:Passes.Count) failures=$($script:Failures.Count)"
foreach ($f in $script:Failures) { Write-Host "  FAIL: $f" }
Write-Host "evidence: $EvidenceDir"
Write-Host "summary : $summaryPath"
if ($script:Failures.Count -gt 0) { exit 1 } else { Write-Host 'All launcher checks passed.'; exit 0 }
