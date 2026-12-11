#NoTrayIcon
; `CriticalObject(obj, 3)` on the release of the v1-H: the probe says how far
; it went before the call.
out := A_ScriptDir "\probe-h1-criticalobject-mode3.txt"
FileDelete, %out%
log(s) {
    global out
    FileAppend, %s%`n, %out%
}

log("version=" A_AhkVersion)
o := {count: 0}
c := CriticalObject(o)
r := CriticalObject(c, 3)
log("mode3_isobject=" IsObject(r))
r.count := 5
log("mode3_read=" r.count " orig=" o.count)
log("end")
ExitApp
