#Warn VarUnset, Off
#NoTrayIcon
; An exploratory probe of the `macro` prefix of the v2-H: a macro that writes a
; global of the script and reads it again.
out := A_ScriptDir "\tree-x-macro-global-write.txt"
if FileExist(out)
    FileDelete(out)
g := "G"
macro mid(p) {
 g := g "!"
 return p "|" g
}
FileAppend("loaded`n", out)
y := mid("M")
FileAppend("call -> " y "|" g "`n", out)
ExitApp()
