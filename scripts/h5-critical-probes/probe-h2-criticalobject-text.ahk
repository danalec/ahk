#NoTrayIcon
; `CriticalObject` on the release of the v2-H when the first parameter is a
; text: the probe says how far it went before the call.
out := A_ScriptDir "\probe-h2-criticalobject-text.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
try {
    s := CriticalObject("x")
    log("text -> type=" Type(s) " isobject=" (IsObject(s) ? 1 : 0))
} catch as e {
    log("text failed -> " e.Message)
}
log("end")
ExitApp
