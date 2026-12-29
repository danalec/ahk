#NoTrayIcon
; The control of the exit of the release of the v2-H: a probe that makes no
; critical section ends the way it always did.
out := A_ScriptDir "\probe-h2-control.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
log("end")
ExitApp
