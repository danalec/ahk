#Warn VarUnset, Off
#NoTrayIcon
; An exploratory probe of the `macro` prefix of the v2-H: a macro that reads in
; an expression a name that is a global of the script and a local of the caller.
out := A_ScriptDir "\tree-x-macro-global-and-local.txt"
if FileExist(out)
    FileDelete(out)
g := "GLOBAL"
caller() {
 local g
 g := "local"
 r := mid("M")
 return r "|" g
}
macro mid(p) {
 return p "|" g
}
FileAppend("loaded`n", out)
y := caller()
FileAppend("call -> " y "`n", out)
ExitApp()
