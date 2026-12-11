#Warn VarUnset, Off
#NoTrayIcon
; `SetNumScrollCapsLockState` called with no argument at the top of the script: the line before says whether the refusal came at the load or at the call.
out := A_ScriptDir "\tree-h2-setnumscrollcapslockstate-run-nowarn.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("before the call`n", out)
x := SetNumScrollCapsLockState()
FileAppend("after the call`n", out)
ExitApp()
