#NoTrayIcon
; The two numbers of `CriticalObject` on the release of the v2-H: whether
; two calls answer the same numbers, and whether the object is made again
; out of the two of them.
out := A_ScriptDir "\probe-h2-criticalobject-modes.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
o := {count: 0}
try {
    c := CriticalObject(o)
    p1 := CriticalObject(c, 1)
    p2 := CriticalObject(c, 2)
    log("p1=" p1 " p2=" p2)
    log("p1_again=" CriticalObject(c, 1) " p2_again=" CriticalObject(c, 2))
    try {
        r := CriticalObject(p1, p2)
        log("rebuilt -> type=" Type(r) " isobject=" (IsObject(r) ? 1 : 0))
        r.count := r.count + 1
        log("rebuilt_read=" r.count " orig=" o.count " through_c=" c.count)
        log("rebuilt_same_as_c=" (r = c ? 1 : 0))
    } catch as e1 {
        log("rebuilt failed -> " e1.Message)
    }
    try {
        q := CriticalObject(o, 1)
        log("p1_of_plain -> type=" Type(q) " value=" (q is Number ? q : "(not a number)"))
    } catch as e2 {
        log("p1_of_plain failed -> " e2.Message)
    }
} catch as e {
    log("call failed -> " e.Message)
}
log("end")
ExitApp
