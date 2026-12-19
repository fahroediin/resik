# Opens the installed app on a small screen and checks that the window stays on it.
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'Only for CI.' }
New-Item -ItemType Directory -Force pictures | Out-Null
Start-Process (Get-Item packages\*-setup.exe).FullName '/S' -Wait
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type 'using System; using System.Runtime.InteropServices;
public static class Win {
  public struct Rect { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out Rect r, int size);
}'
[void][Win]::SetProcessDPIAware()
$exe = Get-ChildItem "$env:LOCALAPPDATA\Resik\resik.exe"
$p = Start-Process $exe -PassThru
for ($i = 0; $i -lt 60 -and $p.MainWindowHandle -eq 0; $i++) { Start-Sleep 1; $p.Refresh() }
Start-Sleep 8
$r = New-Object Win+Rect
[void][Win]::DwmGetWindowAttribute($p.MainWindowHandle, 9, [ref]$r, 16)
$area = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea
"screen $($area.Left),$($area.Top) to $($area.Right),$($area.Bottom); window $($r.Left),$($r.Top) to $($r.Right),$($r.Bottom)"
$all = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$picture = New-Object Drawing.Bitmap $all.Width, $all.Height
[Drawing.Graphics]::FromImage($picture).CopyFromScreen(0, 0, 0, 0, $picture.Size)
$picture.Save("$pwd\pictures\windows.png")
Stop-Process $p.Id
if ($p.MainWindowHandle -eq 0 -or $r.Left -lt $area.Left -or $r.Top -lt $area.Top -or $r.Right -gt $area.Right -or $r.Bottom -gt $area.Bottom) { throw 'The window is not whole on the screen' }
