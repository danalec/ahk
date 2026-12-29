#Warn VarUnset, Off
#NoTrayIcon
; An exploratory probe of the `macro` prefix of the v2-H: a macro that writes
; the variable of the caller with a literal and reads it again, the case of
; `write-caller`, with the read of a second variable beside it.
out := A_ScriptDir "\tree-x-macro-simple-same.txt"
if FileExist(out)
    FileDelete(out)
caller() {
 local v, w
 v := "before"
 w := "W"
 r := mid("M")
 return r "|" v "|" w
}
macro mid(p) {
 v := "changed"
 return p "|" v "|" w
}
FileAppend("loaded`n", out)
y := caller()
FileAppend("call -> " y "`n", out)
ExitApp()
