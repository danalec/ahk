#NoTrayIcon
; The semantics of the `macro` prefix of the v2-H, case `static-shadow`: the answer is the load, and the call when the case has one.
out := A_ScriptDir "\tree-h2-macro-static-shadow.txt"
if FileExist(out)
    FileDelete(out)
shadower() {
 static p := "static-p"
 return sh("arg")
}
macro sh(p) {
 return p
}
FileAppend("loaded`n", out)
y := shadower()
FileAppend("call -> " y "`n", out)
ExitApp()
