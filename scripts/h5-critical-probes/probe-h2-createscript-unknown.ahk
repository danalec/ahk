#NoTrayIcon
; `CreateScript` on the release of the v2-H when the span of two labels or the
; function is not in the script.
out := A_ScriptDir "\probe-h2-createscript-unknown.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)
show(name, s) {
    t := StrReplace(s, "`r", "<CR>")
    t := StrReplace(t, "`n", "<LF>")
    log(name " len=" StrLen(s) " [" t "]")
}

log("version=" A_AhkVersion)
try show("unknown_span", CreateScript("NoStart:End"))
try show("unknown_func", CreateScript("NoFunc{}"))
try show("half_span", CreateScript("Start:NoEnd"))
log("end")
ExitApp

Start:
log("in the span")
End:
return
