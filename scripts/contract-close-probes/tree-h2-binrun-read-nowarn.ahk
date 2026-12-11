#Warn VarUnset, Off
#NoTrayIcon
; `BinRun` read as a value of the v2: a `Func` when the name is a function of a script, and the error of the read when it is not.
out := A_ScriptDir "\tree-h2-binrun-read-nowarn.txt"
if FileExist(out)
    FileDelete(out)
try {
    v := %BinRun%
    FileAppend("BinRun: read -> " Type(v) "`n", out)
} catch as e {
    FileAppend("BinRun: read failed -> " e.Message "`n", out)
}
ExitApp()
