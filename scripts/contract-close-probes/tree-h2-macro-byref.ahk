#NoTrayIcon
; The semantics of the `macro` prefix of the v2-H, case `byref`: the answer is the load, and the call when the case has one.
out := A_ScriptDir "\tree-h2-macro-byref.txt"
if FileExist(out)
    FileDelete(out)
dyn() {
 local d
 d := "dyn"
 return dynmacro(&d)
}
macro dynmacro(&x) {
 return x
}
FileAppend("loaded`n", out)
y := dyn()
FileAppend("call -> " y "`n", out)
ExitApp()
