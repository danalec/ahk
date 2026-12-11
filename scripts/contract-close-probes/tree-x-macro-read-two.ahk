#Warn VarUnset, Off
#NoTrayIcon
; An exploratory probe of the `macro` prefix of the v2-H: a macro that writes
; nothing and reads a variable of the caller twice in one expression.
out := A_ScriptDir "\tree-x-macro-read-two.txt"
if FileExist(out)
    FileDelete(out)
caller() {
 local v
 v := "before"
 r := mid("M")
 return r "|" v
}
macro mid(p) {
 return p "|" v "|" v
}
FileAppend("loaded`n", out)
y := caller()
FileAppend("call -> " y "`n", out)
ExitApp()
