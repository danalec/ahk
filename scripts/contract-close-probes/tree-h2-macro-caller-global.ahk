#NoTrayIcon
; The semantics of the `macro` prefix of the v2-H, case `caller-global`: the answer is the load, and the call when the case has one.
out := A_ScriptDir "\tree-h2-macro-caller-global.txt"
if FileExist(out)
    FileDelete(out)
g := "global"
macro top(p) {
 return p "|" g
}
FileAppend("loaded`n", out)
y := top("P")
FileAppend("call -> " y "`n", out)
ExitApp()
