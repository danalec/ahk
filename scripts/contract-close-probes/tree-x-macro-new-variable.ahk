#Warn VarUnset, Off
#NoTrayIcon
; An exploratory probe of the `macro` prefix of the v2-H: a macro that writes a
; variable the caller does not have and reads it again.
out := A_ScriptDir "\tree-x-macro-new-variable.txt"
if FileExist(out)
    FileDelete(out)
caller() {
 local v
 v := "before"
 r := mid("M")
 return r "|" v
}
macro mid(p) {
 w := "new"
 return p "|" w "|" v
}
FileAppend("loaded`n", out)
y := caller()
FileAppend("call -> " y "`n", out)
ExitApp()
