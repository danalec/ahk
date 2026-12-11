#NoTrayIcon
; The shapes of the argument of `CriticalSection` on the release of the v2-H
; that the other probes do not ask: a text, and a call with two arguments.
out := A_ScriptDir "\probe-h2-criticalsection-shapes.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
try {
    empty := CriticalSection("")
    log("empty -> type=" Type(empty) " value=" (empty is Number ? empty : "(not a number)"))
} catch as e {
    log("empty failed -> " e.Message)
}
try {
    text := CriticalSection("abc")
    log("text -> type=" Type(text) " value=" (text is Number ? text : "(not a number)"))
} catch as e2 {
    log("text failed -> " e2.Message)
}
try {
    two := CriticalSection(1, 2)
    log("two -> type=" Type(two) " value=" (two is Number ? two : "(not a number)"))
} catch as e3 {
    log("two failed -> " e3.Message)
}
log("end")
ExitApp
