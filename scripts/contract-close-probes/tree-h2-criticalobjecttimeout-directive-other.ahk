#NoTrayIcon
; `#CriticalObjectTimeOut Maybe` at the top of the script: the answer is the load.
#CriticalObjectTimeOut Maybe
out := A_ScriptDir "\tree-h2-criticalobjecttimeout-directive-other.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("loaded`n", out)
ExitApp()
