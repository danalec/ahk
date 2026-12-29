#Warn VarUnset, Off
#NoTrayIcon
; `SplashImage` with an image file that is not there: the answer is the value of the call, or the message of the failure.
out := A_ScriptDir "\tree-h2-splashimage-form-file.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("loaded`n", out)
try {
    x := SplashImage("no-such-image.bmp")
    FileAppend("value -> " x "`n", out)
} catch as e {
    FileAppend("failed -> " e.Message "`n", out)
}
ExitApp()
