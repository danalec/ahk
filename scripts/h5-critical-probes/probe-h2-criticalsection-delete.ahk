#NoTrayIcon
; The delete shape of `CriticalSection` on the release of the v2-H: a
; critical section that is not an object is deleted, and the library answers
; something.
out := A_ScriptDir "\probe-h2-criticalsection-delete.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
cs := CriticalSection()
log("call0 -> " cs)
answer := CriticalSection(cs)
log("delete -> type=" Type(answer) " value=" (answer is Number ? answer : "(not a number)") " same=" (answer = cs ? 1 : 0))
log("end")
ExitApp
