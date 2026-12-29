#NoTrayIcon
; `CriticalSection` on the release of the v2-H, called as a function of a
; script without any library included by hand. Every answer is written as it
; is measured, so that a refusal at the load leaves no line at all.
out := A_ScriptDir "\probe-h2-criticalsection.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
try {
    cs := CriticalSection()
    log("call0 -> type=" Type(cs) " value=" (cs is Number ? cs : "(not a number)"))
} catch as e {
    log("call0 failed -> " e.Message)
}
try {
    cs2 := CriticalSection()
    log("call1 -> type=" Type(cs2) " value=" (cs2 is Number ? cs2 : "(not a number)"))
    log("same -> " (cs = cs2 ? 1 : 0))
} catch as e {
    log("call1 failed -> " e.Message)
}
ExitApp
