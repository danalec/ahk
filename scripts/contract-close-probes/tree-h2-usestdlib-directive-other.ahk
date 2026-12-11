#NoTrayIcon
; `#UseStdLib Maybe` at the top of the script: the answer is the load.
#UseStdLib Maybe
out := A_ScriptDir "\tree-h2-usestdlib-directive-other.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("loaded`n", out)
ExitApp()
