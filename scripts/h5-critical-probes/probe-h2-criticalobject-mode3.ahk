#NoTrayIcon
; `CriticalObject(obj, 3)` on the release of the v2-H: the probe says how far
; it went before the call.
out := A_ScriptDir "\probe-h2-criticalobject-mode3.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
o := {count: 0}
try {
    c := CriticalObject(o)
    r := CriticalObject(c, 3)
    log("mode3 -> type=" Type(r) " isobject=" (IsObject(r) ? 1 : 0))
    r.count := 5
    log("mode3_read=" r.count " orig=" o.count)
} catch as e {
    log("mode3 failed -> " e.Message)
}
log("end")
ExitApp
