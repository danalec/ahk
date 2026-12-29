#NoTrayIcon
; `CriticalSection` on the release of the v2-H when it is given a number that
; is not one of its critical sections: the probe says how far it went.
out := A_ScriptDir "\probe-h2-criticalsection-foreign.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
try {
    answer := CriticalSection(12345)
    log("foreign -> type=" Type(answer) " value=" (answer is Number ? answer : "(not a number)"))
} catch as e {
    log("foreign failed -> " e.Message)
}
log("end")
ExitApp
