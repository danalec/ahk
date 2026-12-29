#NoTrayIcon
; `#UseStdLib Off` at the top of the script: the answer is the load.
#UseStdLib Off
out := A_ScriptDir "\tree-h2-usestdlib-directive-off.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("loaded`n", out)
ExitApp()
