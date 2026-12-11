#Warn VarUnset, Off
#NoTrayIcon
; An exploratory probe of the `macro` prefix of the v2-H: a macro that reads a
; variable of the caller, writes it, and reads it again.
out := A_ScriptDir "\tree-x-macro-read-before-write.txt"
if FileExist(out)
    FileDelete(out)
caller() {
 local v
 v := "before"
 return mid("M")
}
macro mid(p) {
 r1 := v
 v := v "!"
 return p "|" r1 "|" v
}
FileAppend("loaded`n", out)
y := caller()
FileAppend("call -> " y "`n", out)
ExitApp()
