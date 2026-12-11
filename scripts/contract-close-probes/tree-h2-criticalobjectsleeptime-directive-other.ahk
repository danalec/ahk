#NoTrayIcon
; `#CriticalObjectSleepTime Maybe` at the top of the script: the answer is the load.
#CriticalObjectSleepTime Maybe
out := A_ScriptDir "\tree-h2-criticalobjectsleeptime-directive-other.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("loaded`n", out)
ExitApp()
