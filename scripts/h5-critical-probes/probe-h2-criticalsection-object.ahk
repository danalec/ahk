#NoTrayIcon
; `CriticalSection` on the release of the v2-H when it is given an object:
; the library deletes the critical sections it made and answers zero.
out := A_ScriptDir "\probe-h2-criticalsection-object.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
cs := CriticalSection()
log("call0 -> " cs)
try {
    answer := CriticalSection({})
    log("object -> type=" Type(answer) " value=" (answer is Number ? answer : "(not a number)"))
} catch as e {
    log("object failed -> " e.Message)
}
log("end")
ExitApp
