#NoTrayIcon
; The semantics of the `macro` prefix of the v2-H, case `own-local`: the answer is the load, and the call when the case has one.
out := A_ScriptDir "\tree-h2-macro-own-local.txt"
if FileExist(out)
    FileDelete(out)
own() {
 local w
 w := "caller-w"
 r := withlocal()
 return r "|" w
}
macro withlocal() {
 local w
 w := "macro-w"
 return w
}
FileAppend("loaded`n", out)
y := own()
FileAppend("call -> " y "`n", out)
ExitApp()
