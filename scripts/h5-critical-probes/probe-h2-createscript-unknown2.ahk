#NoTrayIcon
; `CreateScript` on the release of the v2-H when the span of two labels or the
; function is not in the script, with the reason of every failure.
out := A_ScriptDir "\probe-h2-createscript-unknown2.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)
show(name, s) {
    t := StrReplace(s, "`r", "<CR>")
    t := StrReplace(t, "`n", "<LF>")
    log(name " len=" StrLen(s) " [" t "]")
}

log("version=" A_AhkVersion)
try {
    show("unknown_span", CreateScript("NoStart:End"))
} catch as e1 {
    log("unknown_span failed -> " e1.Message)
}
try {
    show("unknown_func", CreateScript("NoFunc{}"))
} catch as e2 {
    log("unknown_func failed -> " e2.Message)
}
try {
    show("half_span", CreateScript("Start:NoEnd"))
} catch as e3 {
    log("half_span failed -> " e3.Message)
}
try {
    show("reversed_span", CreateScript("End:Start"))
} catch as e4 {
    log("reversed_span failed -> " e4.Message)
}
try {
    show("other_path_func", CreateScript("SpanFunc{}", A_ScriptDir "\span-source.ahk"))
} catch as e5 {
    log("other_path_func failed -> " e5.Message)
}
log("end")
ExitApp

Start:
log("in the span")
End:
return
