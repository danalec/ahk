#Warn VarUnset, Off
#NoTrayIcon
; `SplashImage` with seven parameters, one more than the six of the definition of the library: the answer is the message of the failure.
out := A_ScriptDir "\tree-h2-splashimage-form-seven.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("loaded`n", out)
try {
    x := SplashImage("Off", "a", "b", "c", "d", "e", "f")
    FileAppend("value -> " x "`n", out)
} catch as e {
    FileAppend("failed -> " e.Message "`n", out)
}
ExitApp()
