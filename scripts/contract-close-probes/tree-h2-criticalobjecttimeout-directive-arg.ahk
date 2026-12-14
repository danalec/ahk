#NoTrayIcon
; `#CriticalObjectTimeOut` at the top of the script, with the parameter `1` of its page: the answer is the load.
#CriticalObjectTimeOut 1
out := A_ScriptDir "\tree-h2-criticalobjecttimeout-directive-arg.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("loaded`n", out)
ExitApp()
