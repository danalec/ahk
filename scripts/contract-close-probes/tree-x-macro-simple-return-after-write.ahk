#Warn VarUnset, Off
#NoTrayIcon
; An exploratory probe of the `macro` prefix of the v2-H: a macro that writes
; another variable and returns a variable of the caller alone.
out := A_ScriptDir "\tree-x-macro-simple-return-after-write.txt"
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
 w := "new"
 return v
}
FileAppend("loaded`n", out)
y := caller()
FileAppend("call -> " y "`n", out)
ExitApp()
