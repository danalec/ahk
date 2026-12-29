#Warn VarUnset, Off
#NoTrayIcon
; `SplashImage("Off")`: the answer is the value of the call, or the message of the failure.
out := A_ScriptDir "\tree-h2-splashimage-form-off.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("loaded`n", out)
try {
    x := SplashImage("Off")
    FileAppend("value -> " x "`n", out)
} catch as e {
    FileAppend("failed -> " e.Message "`n", out)
}
ExitApp()
