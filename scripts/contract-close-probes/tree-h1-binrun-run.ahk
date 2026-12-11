#NoTrayIcon
; `BinRun` called with no argument at the top of the script: the line before says whether the refusal came at the load or at the call.
out := A_ScriptDir "\tree-h1-binrun-run.txt"
FileDelete, %out%
FileAppend, before the call`n, %out%
x := BinRun()
FileAppend, after the call`n, %out%
ExitApp
