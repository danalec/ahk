#Warn VarUnset, Off
#NoTrayIcon
; A function that a macro calls reads its own variables: measured on the
; release of the v2-H, the read of the `v` of the helper in the expression of
; the macro is the local of the helper and not the rule of the macro.
out := A_ScriptDir "\y-macro-nested-read.txt"
if FileExist(out)
    FileDelete(out)
caller() {
 local v
 v := "before"
 return mid("M")
}
macro mid(p) {
 return p "|" helper()
}
helper() {
 local v
 v := "h"
 return v
}
FileAppend("loaded`n", out)
y := caller()
FileAppend("call -> " y "`n", out)
ExitApp()
