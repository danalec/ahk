#Warn VarUnset, Off
#NoTrayIcon
; `SplashImage("Show")`: the answer is the value of the call, or the message of the failure.
out := A_ScriptDir "\tree-h2-splashimage-form-show.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("loaded`n", out)
try {
    x := SplashImage("Show")
    FileAppend("value -> " x "`n", out)
} catch as e {
    FileAppend("failed -> " e.Message "`n", out)
}
ExitApp()
