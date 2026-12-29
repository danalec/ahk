#NoTrayIcon
; `#CriticalObjectTimeOut` at the top of the script: the answer is the load.
#CriticalObjectTimeOut
out := A_ScriptDir "\tree-h2-criticalobjecttimeout-directive.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("loaded`n", out)
ExitApp()
