#Warn VarUnset, Off
#NoTrayIcon
; An exploratory probe of the `macro` prefix of the v2-H: a macro that writes a
; variable of the caller twice and reads it after each write.
out := A_ScriptDir "\tree-x-macro-write-twice.txt"
if FileExist(out)
    FileDelete(out)
caller() {
 local v
 v := "before"
 r := mid("M")
 return r "|" v
}
macro mid(p) {
 v := v "!"
 r1 := v
 v := v "?"
 return p "|" r1 "|" v
}
FileAppend("loaded`n", out)
y := caller()
FileAppend("call -> " y "`n", out)
ExitApp()
