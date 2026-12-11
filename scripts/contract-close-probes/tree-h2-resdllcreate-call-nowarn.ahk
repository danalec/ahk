#Warn VarUnset, Off
#NoTrayIcon
; `ResDllCreate` called as a function of a script, inside a function that is never called: the answer is the load, and nothing of the name runs.
out := A_ScriptDir "\tree-h2-resdllcreate-call-nowarn.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("loaded`n", out)
probe() {
    x := ResDllCreate()
}
ExitApp()
