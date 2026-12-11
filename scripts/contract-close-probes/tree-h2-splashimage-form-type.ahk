#Warn VarUnset, Off
#NoTrayIcon
; `SplashImage` read as a value of the v2-H: the answer is the type of the name.
out := A_ScriptDir "\tree-h2-splashimage-form-type.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("loaded`n", out)
try {
    FileAppend("type -> " Type(SplashImage) "`n", out)
} catch as e {
    FileAppend("failed -> " e.Message "`n", out)
}
ExitApp()
