#Warn VarUnset, Off
#NoTrayIcon
; `SplashImage` called with no parameter: the answer is the message of the failure, when the call fails.
out := A_ScriptDir "\tree-h2-splashimage-form-noarg.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("loaded`n", out)
try {
    x := SplashImage()
    FileAppend("value -> " x "`n", out)
} catch as e {
    FileAppend("failed -> " e.Message "`n", out)
}
ExitApp()
