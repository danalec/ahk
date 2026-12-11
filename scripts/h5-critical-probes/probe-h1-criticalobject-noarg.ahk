#NoTrayIcon
; `CriticalObject()` on the release of the v1-H: the object it answers when it
; is given nothing, whether a member of it can be written and read, and
; whether two calls answer two objects.
out := A_ScriptDir "\probe-h1-criticalobject-noarg.txt"
FileDelete, %out%
log(s) {
    global out
    FileAppend, %s%`n, %out%
}

log("version=" A_AhkVersion)
e := CriticalObject()
log("noarg_isobject=" IsObject(e) " text=[" e "]")
e.x := 5
log("noarg_read=" e.x)
f := CriticalObject()
log("second_isobject=" IsObject(f) " same=" (e = f ? 1 : 0))
f.x := 7
log("second_read=" f.x " first_read=" e.x)
log("end")
ExitApp
