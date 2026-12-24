#NoTrayIcon
; `#CriticalObjectSleepTime` at the top of the script: the answer is the load.
#CriticalObjectSleepTime
out := A_ScriptDir "\tree-h1-criticalobjectsleeptime-directive.txt"
FileDelete, %out%
FileAppend, loaded`n, %out%
ExitApp
