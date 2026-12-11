#NoTrayIcon
; `CriticalObject` on the release of the v2-H, called as a function of a
; script: the object it answers, the read and the write of a member of it,
; and what the object it was made of answers.
out := A_ScriptDir "\probe-h2-criticalobject.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
o := {count: 0}
try {
    c := CriticalObject(o)
    log("isobject -> " (IsObject(c) ? 1 : 0) " type=" Type(c))
    c.count := c.count + 1
    log("read -> " c.count " orig -> " o.count)
} catch as e {
    log("call failed -> " e.Message)
}
ExitApp
