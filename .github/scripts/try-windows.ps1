# Install the package silently, plan a schedule, uninstall, and see what is left.
# Meant for a CI machine: it writes Resik settings for the current user.
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'Only for CI: this replaces the Resik settings of the current user.' }

function Confirm-That([string]$What, [bool]$Ok) {
    if (-not $Ok) { throw "FAILED: $What" }
    "ok: $What"
}
function Get-ResikTask { Get-ScheduledTask -TaskPath '\Resik\' -ErrorAction SilentlyContinue }

$folder = "$env:LOCALAPPDATA\Resik"
$settings = "$env:APPDATA\Resik\settings.json"
$setup = (Get-ChildItem packages\*-setup.exe).FullName
Confirm-That 'installer is at most 15 MB' ((Get-Item $setup).Length -le 15MB)

function Install-Resik {
    $run = Start-Process $setup '/S' -Wait -PassThru
    Confirm-That 'silent install' ($run.ExitCode -eq 0 -and (Test-Path "$folder\resik.exe"))
}

# The uninstaller copies itself to TEMP and goes on there, so wait for the result.
function Uninstall-Resik {
    Start-Process "$folder\uninstall.exe" '/S' -Wait
    for ($i = 0; $i -lt 60 -and (Test-Path "$folder\resik.exe"); $i++) { Start-Sleep 1 }
    Confirm-That 'uninstall removes the program' (-not (Test-Path "$folder\resik.exe"))
}

Install-Resik
$info = (Get-Item "$folder\resik.exe").VersionInfo
Confirm-That "version details ($($info.ProductName) $($info.ProductVersion))" ($info.ProductName -eq 'Resik' -and $info.ProductVersion -like '1.*')
$entry = Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Resik'
Confirm-That "listed for this user only ($($entry.DisplayName) $($entry.DisplayVersion), $($entry.Publisher))" ($entry.DisplayName -eq 'Resik')

$json = & "$folder\resik.exe" --job capabilities | Out-String
Confirm-That 'the installed program runs' ($json -match '"os":"windows"')

# A schedule as Resik makes it: the task starts the installed program.
New-Item -ItemType Directory -Force (Split-Path $settings) | Out-Null
'{"schedule":{"scan":{"every":"weekly","day":7,"hour":12}}}' | Set-Content $settings -Encoding ascii
$action = New-ScheduledTaskAction -Execute "$folder\resik.exe" -Argument '--job scan'
$trigger = New-ScheduledTaskTrigger -Weekly -DaysOfWeek Sunday -At 12:00
foreach ($name in 'Scan', 'Clean') { Register-ScheduledTask -TaskPath '\Resik\' -TaskName $name -Action $action -Trigger $trigger | Out-Null }
Confirm-That 'two tasks are planned' (@(Get-ResikTask).Count -eq 2)

# A newer version over this one, and the old uninstaller when an update calls it.
Start-Process $setup '/S', '/UPDATE' -Wait
Confirm-That 'an update keeps the program and the tasks' ((Test-Path "$folder\resik.exe") -and @(Get-ResikTask).Count -eq 2)
Start-Process "$folder\uninstall.exe" '/S', '/UPDATE' -Wait
for ($i = 0; $i -lt 60 -and (Test-Path "$folder\resik.exe"); $i++) { Start-Sleep 1 }
Confirm-That 'the uninstaller keeps the tasks during an update' (@(Get-ResikTask).Count -eq 2)
Install-Resik

Uninstall-Resik
Confirm-That 'uninstall removes the tasks' (@(Get-ResikTask).Count -eq 0)
Confirm-That 'uninstall keeps the settings' (Test-Path $settings)

# What the uninstaller starts when the user ticks the box to delete the data too.
Install-Resik
'note' | Set-Content "$(Split-Path $settings)\mine.txt"
$run = Start-Process "$folder\resik.exe" '--job', 'remove-data' -Wait -PassThru
Confirm-That 'removing the data deletes the settings' ($run.ExitCode -eq 0 -and -not (Test-Path $settings))
Confirm-That 'and leaves a file that is not from Resik' (Test-Path "$(Split-Path $settings)\mine.txt")
Uninstall-Resik
