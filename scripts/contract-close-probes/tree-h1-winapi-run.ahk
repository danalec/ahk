#NoTrayIcon
; `WinApi` called with no argument at the top of the script: the line before says whether the refusal came at the load or at the call.
out := A_ScriptDir "\tree-h1-winapi-run.txt"
FileDelete, %out%
FileAppend, before the call`n, %out%
x := WinApi()
FileAppend, after the call`n, %out%
ExitApp
