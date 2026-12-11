#Warn VarUnset, Off
#NoTrayIcon
; `SplashImage` read as a value of the v2: a `Func` when the name is a function of a script, and the error of the read when it is not.
out := A_ScriptDir "\tree-h2-splashimage-read-nowarn.txt"
if FileExist(out)
    FileDelete(out)
try {
    v := %SplashImage%
    FileAppend("SplashImage: read -> " Type(v) "`n", out)
} catch as e {
    FileAppend("SplashImage: read failed -> " e.Message "`n", out)
}
ExitApp()
