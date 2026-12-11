#Warn VarUnset, Off
#NoTrayIcon
; The arity of `SplashImage`: a call with no parameter and with one to seven of them, each one inside a `try` of its own.
out := A_ScriptDir "\tree-h2-splashimage-form-arity.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("loaded`n", out)
try {
    x := SplashImage()
    FileAppend("0 -> value " x "`n", out)
} catch as e {
    FileAppend("0 -> " e.Message "`n", out)
}
try {
    x := SplashImage("a")
    FileAppend("1 -> value " x "`n", out)
} catch as e {
    FileAppend("1 -> " e.Message "`n", out)
}
try {
    x := SplashImage("a", "b")
    FileAppend("2 -> value " x "`n", out)
} catch as e {
    FileAppend("2 -> " e.Message "`n", out)
}
try {
    x := SplashImage("a", "b", "c")
    FileAppend("3 -> value " x "`n", out)
} catch as e {
    FileAppend("3 -> " e.Message "`n", out)
}
try {
    x := SplashImage("a", "b", "c", "d")
    FileAppend("4 -> value " x "`n", out)
} catch as e {
    FileAppend("4 -> " e.Message "`n", out)
}
try {
    x := SplashImage("a", "b", "c", "d", "e")
    FileAppend("5 -> value " x "`n", out)
} catch as e {
    FileAppend("5 -> " e.Message "`n", out)
}
try {
    x := SplashImage("a", "b", "c", "d", "e", "f")
    FileAppend("6 -> value " x "`n", out)
} catch as e {
    FileAppend("6 -> " e.Message "`n", out)
}
try {
    x := SplashImage("a", "b", "c", "d", "e", "f", "g")
    FileAppend("7 -> value " x "`n", out)
} catch as e {
    FileAppend("7 -> " e.Message "`n", out)
}
ExitApp()
