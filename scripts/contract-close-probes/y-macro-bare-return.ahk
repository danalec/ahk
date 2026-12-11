#Warn VarUnset, Off
#NoTrayIcon
; The bare `return v` of a macro, measured on the release of the v2-H: the
; name of the caller that the macro did not write.
out := A_ScriptDir "\y-macro-bare-return.txt"
if FileExist(out)
    FileDelete(out)
caller() {
 local v
 v := "before"
 return mid("M")
}
macro mid(p) {
 return v
}
y := caller()
FileAppend("call -> " y "`n", out)
ExitApp()
