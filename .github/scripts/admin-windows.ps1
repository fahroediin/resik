# Admin actions and a real Defender find. Only for a throwaway CI machine.
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'Only for CI: this changes the system.' }
$script:failed = 0
function Test-That([string]$What, [bool]$Ok) {
    if ($Ok) { "ok: $What" } else { "FAILED: $What"; $script:failed++ }
}
$data = "$env:LOCALAPPDATA\Resik"; $exe = "$data\resik.exe"
Start-Process (Get-ChildItem packages\*-setup.exe).FullName '/S' -Wait
New-Item -ItemType Directory -Force "$data\ipc" | Out-Null

$check = Start-Process $exe '--job', 'elevation-check' -Wait -PassThru
Test-That "elevation, there and back (exit $($check.ExitCode))" ($check.ExitCode -eq 0)

# The same call that the window makes. This machine already runs as admin.
function Invoke-Action([string]$Action, [string]$Payload) {
    $id = [guid]::NewGuid().ToString()
    [IO.File]::WriteAllText("$data\ipc\$id.in.json", "{`"action`":`"$Action`",`"payload`":$Payload}")
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $run = Start-Process $exe '--elevated', $Action, '--id', $id, '--user-data', $data -Wait -PassThru
    $file = "$data\ipc\$id.out.json"
    $text = if (Test-Path $file) { [IO.File]::ReadAllText($file) } else { '{}' }
    Write-Host "$Action $Payload -> exit $($run.ExitCode), $([int]$clock.Elapsed.TotalSeconds) s, $($text.Substring(0, [Math]::Min(700, $text.Length)))"
    $text | ConvertFrom-Json
}

Test-That 'TRIM' ((Invoke-Action optimize '"trim"').status -eq 'ok')
# Windows Server has no System Restore, and that must not look like "no restore points".
$server = (Get-CimInstance Win32_OperatingSystem).ProductType -ne 1
Test-That "restore points (server: $server)" ((Invoke-Action optimize '"restore-points"').status -eq $(if ($server) { 'error' } else { 'ok' }))

'old' | Set-Content "$env:windir\Temp\resik-old.tmp"; (Get-Item "$env:windir\Temp\resik-old.tmp").LastWriteTime = (Get-Date).AddDays(-30)
'new' | Set-Content "$env:windir\Temp\resik-new.tmp"
$clean = Invoke-Action clean '["windows-temp","windows-update","delivery-optimization","error-reports"]'
Test-That 'clean the admin targets' ($clean.status -eq 'ok' -and -not ($clean.result | Where-Object status -ne 'cleaned'))
Test-That 'only the old file went' (-not (Test-Path "$env:windir\Temp\resik-old.tmp") -and (Test-Path "$env:windir\Temp\resik-new.tmp"))

# A process of SYSTEM.
$act = New-ScheduledTaskAction -Execute 'ping.exe' -Argument '-n 3000 127.0.0.1'
Register-ScheduledTask -TaskName ResikPing -Action $act -User SYSTEM | Out-Null
Start-ScheduledTask ResikPing
for ($i = 0; $i -lt 50 -and -not ($ping = Get-Process ping -ErrorAction SilentlyContinue); $i++) { Start-Sleep -Milliseconds 200 }
$started = $ping.StartTime.ToFileTimeUtc()
$end = Invoke-Action end-processes "[{`"pid`":$($ping.Id),`"started`":`"1`"}]"
Test-That 'a process with another start time is left alone' ($null -ne (Get-Process -Id $ping.Id -ErrorAction SilentlyContinue))
$end = Invoke-Action end-processes "[{`"pid`":$($ping.Id),`"started`":`"$started`"}]"
Test-That 'a process of SYSTEM is ended' ($end.result.ended -eq 1 -and -not (Get-Process -Id $ping.Id -ErrorAction SilentlyContinue))
$lsass = Get-Process lsass
$locked = Invoke-Action end-processes "[{`"pid`":$($lsass.Id),`"started`":`"$($lsass.StartTime.ToFileTimeUtc())`"}]"
Test-That 'a Windows process stays locked' ($locked.result.locked -eq 1 -and $locked.result.ended -eq 0)

$run = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Run'
$approved = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
Set-ItemProperty $run ResikTest 'C:\Windows\System32\cmd.exe /c exit'
foreach ($on in 'false', 'true') {
    $set = Invoke-Action startup-set "{`"id`":`"machine-run|ResikTest`",`"enabled`":$on}"
    $first = (Get-ItemProperty $approved).ResikTest[0]
    Test-That "startup for all users, enabled $on (state $first)" ($set.status -eq 'ok' -and (($first -band 1) -eq 0) -eq ($on -eq 'true'))
}

$all = Invoke-Action analyze '{"mount":"C:\\"}'
Test-That 'full analysis as admin' ($all.status -eq 'ok' -and $all.result.summary.counted -gt 10GB)

foreach ($kind in 'off', 'full', 'reduced') {
    $power = Invoke-Action optimize "`"hibernate-$kind`""
    "hibernate-$kind on this machine: $($power.status) $($power.message)"
    Test-That "hibernation $kind gets an answer" ($power.status -in 'ok', 'error')
}
powercfg /a

$dism = Invoke-Action optimize '"component-cleanup"'
Test-That "old Windows components" ($dism.status -eq 'ok')
$dism.result | Out-String

# Defender is told to skip the disks of these machines; let it look again.
$prefs = Get-MpPreference
"exclusions: $($prefs.ExclusionPath -join ', '); real-time off: $($prefs.DisableRealtimeMonitoring)"
if ($prefs.ExclusionPath) { Remove-MpPreference -ExclusionPath $prefs.ExclusionPath }
New-Item -ItemType Directory -Force "$env:APPDATA\Resik" | Out-Null
'{"schedule":{"scan":{"every":"weekly","day":7,"hour":12}}}' | Set-Content "$env:APPDATA\Resik\settings.json" -Encoding ascii
$scan = Start-Process $exe '--job', 'scan' -Wait -PassThru
Get-Content "$data\logs\*.jsonl" | Where-Object { $_ -match '"virus-scan"' } | Select-Object -Last 1
Test-That "a planned quick scan (exit $($scan.ExitCode))" ($scan.ExitCode -eq 0)

# The folder scan of the window, with a file that Defender has to find.
New-Item -ItemType Directory -Force dist | Out-Null
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib -- --ignored --nocapture a_real_folder_scan_reports_eicar
Test-That 'a folder scan reports EICAR' ($LASTEXITCODE -eq 0)
Get-MpThreatDetection | Format-List ThreatID, InitialDetectionTime, ActionSuccess, Resources
if ($script:failed) { throw "$($script:failed) checks failed" }
