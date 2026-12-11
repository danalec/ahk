#NoTrayIcon
; `#UseStdLib` at the top of the script: the answer is the load.
#UseStdLib
out := A_ScriptDir "\tree-h1-usestdlib-directive.txt"
FileDelete, %out%
FileAppend, loaded`n, %out%
ExitApp
