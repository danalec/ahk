#NoTrayIcon
; The number of the parameters `CreateScript` takes on the release of the
; v2-H.
out := A_ScriptDir "\probe-h2-createscript-arity.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
try {
    s := CreateScript("x := 1", A_ScriptFullPath, "secret")
    log("three=" StrLen(s))
} catch as e {
    log("three failed -> " e.Message)
}
try {
    t := CreateScript("x := 1", A_ScriptFullPath, "secret", "one more")
    log("four=" StrLen(t))
} catch as e2 {
    log("four failed -> " e2.Message)
}
log("end")
ExitApp
