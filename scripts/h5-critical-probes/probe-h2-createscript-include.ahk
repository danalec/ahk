#NoTrayIcon
#Include span-source-v2.ahk
out := A_ScriptDir "\probe-h2-createscript-include.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)
show(name, s) {
    t := StrReplace(s, "`r", "<CR>")
    t := StrReplace(t, "`n", "<LF>")
    log(name " len=" StrLen(s) " [" t "]")
}
log("version=" A_AhkVersion)
try show("included_span", CreateScript("SpanStart:SpanEnd"))
try show("included_func", CreateScript("SpanFunc{}"))
log("end")
ExitApp