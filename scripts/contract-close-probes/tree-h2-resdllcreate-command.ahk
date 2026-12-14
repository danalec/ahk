#NoTrayIcon
; `ResDllCreate` written as a command, inside a function that is never called: the answer is the load, and the command never runs.
out := A_ScriptDir "\tree-h2-resdllcreate-command.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("loaded`n", out)
probe() {
    ResDllCreate, On
}
ExitApp()
