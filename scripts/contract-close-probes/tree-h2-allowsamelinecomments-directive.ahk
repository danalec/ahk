#NoTrayIcon
; `#AllowSameLineComments` at the top of the script: the answer is the load.
#AllowSameLineComments
out := A_ScriptDir "\tree-h2-allowsamelinecomments-directive.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("loaded`n", out)
ExitApp()
