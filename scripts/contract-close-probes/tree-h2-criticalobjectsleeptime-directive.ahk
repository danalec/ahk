#NoTrayIcon
; `#CriticalObjectSleepTime` at the top of the script: the answer is the load.
#CriticalObjectSleepTime
out := A_ScriptDir "\tree-h2-criticalobjectsleeptime-directive.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("loaded`n", out)
ExitApp()
