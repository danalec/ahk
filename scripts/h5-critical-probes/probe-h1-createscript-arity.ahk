#NoTrayIcon
; The number of the parameters `CreateScript` takes on the release of the
; v1-H: the probe says how far it went before the call.
out := A_ScriptDir "\probe-h1-createscript-arity.txt"
FileDelete, %out%
log(s) {
    global out
    FileAppend, %s%`n, %out%
}

log("version=" A_AhkVersion)
s := CreateScript("x := 1", A_ScriptFullPath, "secret")
log("three=" StrLen(s))
t := CreateScript("x := 1", A_ScriptFullPath, "secret", "one more")
log("four=" StrLen(t))
log("end")
ExitApp
