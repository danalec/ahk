#NoTrayIcon
; `#CriticalObjectTimeOut` at the top of the script: the answer is the load.
#CriticalObjectTimeOut
out := A_ScriptDir "\tree-h1-criticalobjecttimeout-directive.txt"
FileDelete, %out%
FileAppend, loaded`n, %out%
ExitApp
