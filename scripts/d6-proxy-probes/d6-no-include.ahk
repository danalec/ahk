#NoTrayIcon
; `ThreadObj` of the v2-H called without the library included by hand: is the
; name a function of the script, the way `ObjShare` and `getvar` are?
out := A_ScriptDir "\d6-no-include.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("main: before the call")
before := A_TickCount
t := ThreadObj('FileAppend("x", "*")')
log("main: the call took " (A_TickCount - before) " ms and isobject=" (IsObject(t) ? "yes" : "no"))
ExitApp
