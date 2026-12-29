#NoTrayIcon
; The semantics of the `macro` prefix of the v2-H, case `read-caller`: the answer is the load, and the call when the case has one.
out := A_ScriptDir "\tree-h2-macro-read-caller.txt"
if FileExist(out)
    FileDelete(out)
caller() {
 local v
 v := "before"
 r := mid()
 return r "|" v
}
macro mid() {
 return v
}
FileAppend("loaded`n", out)
y := caller()
FileAppend("call -> " y "`n", out)
ExitApp()
