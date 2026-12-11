#Warn VarUnset, Off
#NoTrayIcon
; An exploratory probe of the `macro` prefix of the v2-H: a macro that writes
; another variable of the caller with an expression and reads two of them.
out := A_ScriptDir "\tree-x-macro-expr-other.txt"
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
 w := "x" "y"
 return p "|" v "|" w
}
FileAppend("loaded`n", out)
y := caller()
FileAppend("call -> " y "`n", out)
ExitApp()
