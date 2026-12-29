param([string]$Exe, [string]$Script)
$ErrorActionPreference = 'Continue'
Add-Type -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, System.IntPtr lp);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr h, out uint pid);
[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(System.IntPtr h, System.Text.StringBuilder s, int n);
[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassNameW(System.IntPtr h, System.Text.StringBuilder s, int n);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(System.IntPtr h);
[DllImport("user32.dll")] public static extern bool IsIconic(System.IntPtr h);
public delegate bool EnumProc(System.IntPtr h, System.IntPtr lp);
'@ -Name Cap3 -Namespace W
$p = Start-Process -FilePath $Exe -ArgumentList $Script -PassThru
Start-Sleep -Milliseconds 2500
$target = [uint32]$p.Id
$found = New-Object System.Collections.ArrayList
$cb = [W.Cap3+EnumProc]{
  param($h, $lp)
  $pid2 = 0u
  [void][W.Cap3]::GetWindowThreadProcessId($h, [ref]$pid2)
  if ($pid2 -eq $target) {
    $c = New-Object System.Text.StringBuilder 256
    [void][W.Cap3]::GetClassNameW($h, $c, 256)
    $t = New-Object System.Text.StringBuilder 512
    [void][W.Cap3]::GetWindowTextW($h, $t, 512)
    $v = [W.Cap3]::IsWindowVisible($h)
    $i = [W.Cap3]::IsIconic($h)
    [void]$found.Add(("hwnd={0} class='{1}' title='{2}' visible={3} iconic={4}" -f $h, $c, $t, $v, $i))
  }
  return $true
}
[void][W.Cap3]::EnumWindows($cb, [System.IntPtr]::Zero)
"top-level windows of PID $target : $($found.Count)"
foreach ($w in $found) { "  $w" }
if (!$p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
