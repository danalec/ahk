#Warn VarUnset, Off
#NoTrayIcon
; An exploratory probe of the `macro` prefix of the v2-H: a macro that
; concatenates onto a variable of the caller and reads it again.
out := A_ScriptDir "\tree-x-macro-compound.txt"
if FileExist(out)
    FileDelete(out)
caller() {
 local v
 v := "before"
 r := mid("M")
 return r "|" v
}
macro mid(p) {
 v .= "!"
 return p "|" v
}
FileAppend("loaded`n", out)
y := caller()
FileAppend("call -> " y "`n", out)
ExitApp()
