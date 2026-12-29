#NoTrayIcon
; `#UseStdLib` at the top of the script: the answer is the load.
#UseStdLib
out := A_ScriptDir "\tree-h2-usestdlib-directive.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("loaded`n", out)
ExitApp()
