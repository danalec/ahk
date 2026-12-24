param([string]$Exe, [string]$Script)
$ErrorActionPreference = 'Continue'
Add-Type -MemberDefinition @'
[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern System.IntPtr FindWindowExW(System.IntPtr parent, System.IntPtr after, string cls, string title);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr h, out uint pid);
[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassNameW(System.IntPtr h, System.Text.StringBuilder s, int n);
[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(System.IntPtr h, System.Text.StringBuilder s, int n);
'@ -Name CapM -Namespace WM
$p = Start-Process -FilePath $Exe -ArgumentList $Script -PassThru
Start-Sleep -Milliseconds 2500
$target = [uint32]$p.Id
$HWND_MESSAGE = [System.IntPtr](-3)
$found = New-Object System.Collections.ArrayList
$prev = [System.IntPtr]::Zero
while ($true) {
  $h = [WM.CapM]::FindWindowExW($HWND_MESSAGE, $prev, $null, $null)
  if ($h -eq [System.IntPtr]::Zero) { break }
  $prev = $h
  $pid2 = 0u
  [void][WM.CapM]::GetWindowThreadProcessId($h, [ref]$pid2)
  if ($pid2 -eq $target) {
    $c = New-Object System.Text.StringBuilder 256
    [void][WM.CapM]::GetClassNameW($h, $c, 256)
    $t = New-Object System.Text.StringBuilder 512
    [void][WM.CapM]::GetWindowTextW($h, $t, 512)
    [void]$found.Add(("hwnd={0} class='{1}' title='{2}'" -f $h, $c, $t))
  }
}
"message-only windows of PID $target : $($found.Count)"
foreach ($w in $found) { "  $w" }
if (!$p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
