#NoTrayIcon
; `#UseStdLib` at the top of the script, with the parameter `On` of its page: the answer is the load.
#UseStdLib On
out := A_ScriptDir "\tree-h1-usestdlib-directive-arg.txt"
FileDelete, %out%
FileAppend, loaded`n, %out%
ExitApp
