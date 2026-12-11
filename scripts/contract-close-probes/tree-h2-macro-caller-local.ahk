#NoTrayIcon
; The semantics of the `macro` prefix of the v2-H, case `caller-local`: the answer is the load, and the call when the case has one.
out := A_ScriptDir "\tree-h2-macro-caller-local.txt"
if FileExist(out)
    FileDelete(out)
caller() {
 local v
 v := "before"
 r := mid("M")
 return r "|" v
}
macro mid(p) {
 v := v "!"
 return p "|" v
}
FileAppend("loaded`n", out)
y := caller()
FileAppend("call -> " y "`n", out)
ExitApp()
