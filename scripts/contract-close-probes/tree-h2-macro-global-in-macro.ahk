#NoTrayIcon
; The semantics of the `macro` prefix of the v2-H, case `global-in-macro`: the answer is the load, and the call when the case has one.
out := A_ScriptDir "\tree-h2-macro-global-in-macro.txt"
if FileExist(out)
    FileDelete(out)
macro bad(p) {
 global g
 return p
}
FileAppend("loaded`n", out)
ExitApp()
