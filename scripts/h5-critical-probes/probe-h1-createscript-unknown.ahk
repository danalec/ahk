#NoTrayIcon
; `CreateScript` on the release of the v1-H when the span of two labels or the
; function is not in the script: the probe says how far it went.
out := A_ScriptDir "\probe-h1-createscript-unknown.txt"
FileDelete, %out%
log(s) {
    global out
    FileAppend, %s%`n, %out%
}
show(name, s) {
    global out
    t := StrReplace(s, "`r", "<CR>")
    t := StrReplace(t, "`n", "<LF>")
    FileAppend, % name " len=" StrLen(s) " [" t "]`n", %out%
}

log("version=" A_AhkVersion)
show("unknown_span", CreateScript("NoStart:End"))
show("unknown_func", CreateScript("NoFunc{}"))
show("half_span", CreateScript("Start:NoEnd"))
log("end")
ExitApp

Start:
FileAppend, % "in the span`n", %out%
End:
Return
