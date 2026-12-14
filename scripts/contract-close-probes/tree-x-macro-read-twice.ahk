#Warn VarUnset, Off
#NoTrayIcon
; An exploratory probe of the `macro` prefix of the v2-H: a macro that writes
; a variable of the caller and reads it twice.
out := A_ScriptDir "\tree-x-macro-read-twice.txt"
if FileExist(out)
    FileDelete(out)
caller() {
 local v
 v := "before"
 return mid("M")
}
macro mid(p) {
 v := v "!"
 return p "|" v "|" v
}
FileAppend("loaded`n", out)
y := caller()
FileAppend("call -> " y "`n", out)
ExitApp()
