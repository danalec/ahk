#NoTrayIcon
; One `CriticalSection()` and nothing else on the release of the v2-H: does
; the process end, or does the teardown of the library hang it?
out := A_ScriptDir "\probe-h2-criticalsection-exit.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
cs := CriticalSection()
log("call0 -> " cs)
log("end")
ExitApp
