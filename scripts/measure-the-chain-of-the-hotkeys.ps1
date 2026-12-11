# Measure the chain of the hotkeys that click themselves, and capture the keys
# that the chain sends.
#
# The chain sends real keys, and they land in the window that has the focus.
# The harness gives the focus to a window of its own and refuses to run when
# that window is not the one of the focus: nothing is ever written into the
# window that the person is working on.
#
#   .\measure-the-chain-of-the-hotkeys.ps1 -Exe <exe> -Script <probe.ahk> -Directory <dir>
#                       [-ExeArgs @('--dialect=v1','--wait')] [-MaxSeconds 12]
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$Script,
    [Parameter(Mandatory = $true)][string]$Directory,
    [string[]]$ExeArgs = @(),
    [double]$MaxSeconds = 12
)

$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Fg {
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint idAttach, uint idAttachTo, bool fAttach);
    [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hwnd, int cmd);
}
'@

function Bring-ToFront([IntPtr]$hwnd) {
    $foreground = [Fg]::GetForegroundWindow()
    $owner = [uint32]0
    $thread_of_the_foreground = [Fg]::GetWindowThreadProcessId($foreground, [ref]$owner)
    $thread_of_this = [Fg]::GetCurrentThreadId()
    # The thread of the window that has the focus has to let this one in:
    # Windows refuses SetForegroundWindow to a process that did not have the
    # last input.
    [Fg]::AttachThreadInput($thread_of_this, $thread_of_the_foreground, $true) | Out-Null
    [Fg]::ShowWindow($hwnd, 9) | Out-Null
    [Fg]::BringWindowToTop($hwnd) | Out-Null
    [Fg]::SetForegroundWindow($hwnd) | Out-Null
    [Fg]::AttachThreadInput($thread_of_this, $thread_of_the_foreground, $false) | Out-Null
}

$form = New-Object System.Windows.Forms.Form
$form.Text = 'the chain of the hotkeys'
$form.TopMost = $true
$form.Width = 460
$form.Height = 180
$form.StartPosition = 'Manual'
$form.Location = New-Object System.Drawing.Point(40, 40)
$box = New-Object System.Windows.Forms.TextBox
$box.Multiline = $true
$box.Dock = 'Fill'
$box.Font = New-Object System.Drawing.Font('Consolas', 12)
$form.Controls.Add($box)

$null = $form.Show()
[System.Windows.Forms.Application]::DoEvents()
$box.Focus()
$got_the_focus = $false
for ($attempt = 1; $attempt -le 20; $attempt++) {
    Bring-ToFront $form.Handle
    $form.Activate()
    [System.Windows.Forms.Application]::DoEvents()
    Start-Sleep -Milliseconds 150
    if ([Fg]::GetForegroundWindow() -eq $form.Handle) {
        $got_the_focus = $true
        break
    }
}

if (-not $got_the_focus) {
    $form.Close()
    'abort: the window of the capture is not the window of the focus'
    exit 3
}

$stdout = Join-Path $Directory 'stdout.txt'
$stderr = Join-Path $Directory 'stderr.txt'
$process = Start-Process -FilePath $Exe -ArgumentList ($ExeArgs + @($Script)) `
    -WorkingDirectory $Directory `
    -NoNewWindow -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr

$start = Get-Date
$lost_the_focus = $false
while (-not $process.HasExited) {
    if (((Get-Date) - $start).TotalSeconds -ge $MaxSeconds) { break }
    [System.Windows.Forms.Application]::DoEvents()
    if ([Fg]::GetForegroundWindow() -ne $form.Handle) {
        $lost_the_focus = $true
        break
    }
    Start-Sleep -Milliseconds 40
}

if (-not $process.HasExited) {
    try { $process.Kill() } catch {}
    "process: it did not end in $MaxSeconds s, the harness killed it"
} else {
    "exit: $($process.ExitCode)"
}
if ($lost_the_focus) { 'the window of the capture lost the focus: the run was stopped' }

Start-Sleep -Milliseconds 250
[System.Windows.Forms.Application]::DoEvents()
$text = $box.Text
[System.IO.File]::WriteAllText((Join-Path $Directory 'captured.txt'), $text, (New-Object System.Text.UTF8Encoding($false)))
$form.Close()
'captured: ' + ($text -replace "`r?`n", ' | ')
