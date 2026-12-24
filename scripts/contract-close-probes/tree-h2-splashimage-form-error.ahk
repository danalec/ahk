#Warn VarUnset, Off
#NoTrayIcon
; The shape of the failure of a call of `SplashImage` with a parameter: the message, the what, the extra, the file and the line.
out := A_ScriptDir "\tree-h2-splashimage-form-error.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("loaded`n", out)
try {
    x := SplashImage("Off")
    FileAppend("value -> " x "`n", out)
} catch as e {
    FileAppend("message -> " e.Message "`n", out)
    FileAppend("what -> " e.What "`n", out)
    FileAppend("extra -> " e.Extra "`n", out)
    FileAppend("file -> " e.File "`n", out)
    FileAppend("line -> " e.Line "`n", out)
}
ExitApp()
