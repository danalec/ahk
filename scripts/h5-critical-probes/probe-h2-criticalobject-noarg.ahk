#NoTrayIcon
; `CriticalObject()` on the release of the v2-H: the object it answers when it
; is given nothing, whether a member of it can be written and read, and
; whether two calls answer two objects.
out := A_ScriptDir "\probe-h2-criticalobject-noarg.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
try {
    e := CriticalObject()
    log("noarg -> type=" Type(e) " isobject=" (IsObject(e) ? 1 : 0))
    e.x := 5
    log("noarg_read=" e.x)
    f := CriticalObject()
    log("second -> type=" Type(f) " same=" (e = f ? 1 : 0))
    f.x := 7
    log("second_read=" f.x " first_read=" e.x)
} catch as err {
    log("noarg failed -> " err.Message)
}
log("end")
ExitApp
