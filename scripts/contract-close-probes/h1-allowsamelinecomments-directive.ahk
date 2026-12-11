#NoTrayIcon
; `#AllowSameLineComments` at the top of the script: the answer is the load.
#AllowSameLineComments
out := A_ScriptDir "\h1-allowsamelinecomments-directive.txt"
FileDelete, %out%
FileAppend, loaded`n, %out%
ExitApp
