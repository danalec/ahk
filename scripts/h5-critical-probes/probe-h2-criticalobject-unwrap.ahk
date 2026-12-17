#NoTrayIcon
; The second parameter of `CriticalObject` on the release of the v2-H: the
; reference of the object (`1`) and the reference of the critical section
; (`2`), and what the call answers when it is given nothing.
out := A_ScriptDir "\probe-h2-criticalobject-unwrap.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
o := {count: 0}
try {
    c := CriticalObject(o)
    log("isobject -> " (IsObject(c) ? 1 : 0))
    p := CriticalObject(c, 1)
    log("objref -> type=" Type(p) " value=" (p is Number ? p : "(not a number)"))
    q := CriticalObject(c, 2)
    log("crisec -> type=" Type(q) " value=" (q is Number ? q : "(not a number)"))
} catch as e {
    log("call failed -> " e.Message)
}
try {
    e := CriticalObject()
    log("noarg -> type=" Type(e) " isobject=" (IsObject(e) ? 1 : 0))
} catch as e2 {
    log("noarg failed -> " e2.Message)
}
ExitApp
