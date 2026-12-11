#Warn VarUnset, Off
#NoTrayIcon
; `WinApi` read as a value of the v2: a `Func` when the name is a function of a script, and the error of the read when it is not.
out := A_ScriptDir "\tree-h2-winapi-read-nowarn.txt"
if FileExist(out)
    FileDelete(out)
try {
    v := %WinApi%
    FileAppend("WinApi: read -> " Type(v) "`n", out)
} catch as e {
    FileAppend("WinApi: read failed -> " e.Message "`n", out)
}
ExitApp()
