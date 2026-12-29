#NoTrayIcon
; `CriticalObject` asked of the tree under the h2: the line before the call
; says whether the refusal came at the load or at the call.
out := A_ScriptDir "\tree-h2-criticalobject.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("before the call")
o := {count: 0}
c := CriticalObject(o)
log("isobject -> " (IsObject(c) ? 1 : 0))
log("end")
ExitApp
