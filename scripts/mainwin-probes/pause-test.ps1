param([string]$Exe)
$ErrorActionPreference = 'Continue'
$dir = 'C:\Users\danalec\Documents\src\ahk-project\ahk\target\ks-v19-probe'
$p = Start-Process -FilePath $Exe -ArgumentList "$dir\mainwin-alive.ahk" -PassThru
Start-Sleep -Milliseconds 1300
$raw = (Get-Content "$dir\mainwin-alive.hwnd" -Raw).Trim()
$last = ($raw -split "`n" | Where-Object { $_.Trim() -ne '' } | Select-Object -Last 1).Trim()
$hwnd = [IntPtr]([long]$last)
Add-Type -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool IsWindowVisible(System.IntPtr h);
[DllImport("user32.dll")] public static extern bool PostMessageW(System.IntPtr h, uint msg, System.IntPtr w, System.IntPtr l);
'@ -Name P1 -Namespace W
"hwnd=$hwnd before Pause visible=" + [W.P1]::IsWindowVisible($hwnd)
[void][W.P1]::PostMessageW($hwnd, 0x0111, [IntPtr]65403, [IntPtr]::Zero)
Start-Sleep -Milliseconds 900
"after Pause(65403) visible=" + [W.P1]::IsWindowVisible($hwnd)
if (!$p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
