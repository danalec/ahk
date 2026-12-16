#NoTrayIcon
; `CriticalSection` asked of the tree under the h2: the line before the call
; says whether the refusal came at the load or at the call.
out := A_ScriptDir "\tree-h2-criticalsection.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("before the call")
cs := CriticalSection()
log("call0 -> " cs)
log("end")
ExitApp
