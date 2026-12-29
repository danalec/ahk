#Warn VarUnset, Off
#NoTrayIcon
; `ResDllCreate` read as a value of the v2: a `Func` when the name is a function of a script, and the error of the read when it is not.
out := A_ScriptDir "\tree-h2-resdllcreate-read-nowarn.txt"
if FileExist(out)
    FileDelete(out)
try {
    v := %ResDllCreate%
    FileAppend("ResDllCreate: read -> " Type(v) "`n", out)
} catch as e {
    FileAppend("ResDllCreate: read failed -> " e.Message "`n", out)
}
ExitApp()
