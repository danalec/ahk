#Warn VarUnset, Off
#NoTrayIcon
; `WinApi` called with no argument at the top of the script: the line before says whether the refusal came at the load or at the call.
out := A_ScriptDir "\tree-h2-winapi-run-nowarn.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("before the call`n", out)
x := WinApi()
FileAppend("after the call`n", out)
ExitApp()
