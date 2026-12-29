#NoTrayIcon
; The smoke of the launcher: the release of the v1-H writes one file and
; ends. Nothing here opens a window.
out = %A_ScriptDir%\smoke-v1.txt
FileAppend, version=%A_AhkVersion%`n, %out%
FileAppend, hwnd=%A_ScriptHwnd%`n, %out%
FileAppend, pid=%A_PID%`n, %out%
ExitApp
