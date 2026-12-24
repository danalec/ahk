#NoTrayIcon
; The semantics of the `macro` prefix of the v2-H, case `tab-after-keyword`: the answer is the load, and the call when the case has one.
out := A_ScriptDir "\tree-h2-macro-tab-after-keyword.txt"
if FileExist(out)
    FileDelete(out)
macro	tabbed(p) {
 return p
}
FileAppend("loaded`n", out)
ExitApp()
