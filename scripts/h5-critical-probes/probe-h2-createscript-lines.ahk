#NoTrayIcon
#Include span-source.ahk
; The lines `CreateScript` answers on the release of the v2-H: every line of
; the script is numbered in a comment, so that the answer says which lines
; the span of two labels and the function take.
out := A_ScriptDir "\probe-h2-createscript-lines.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)
show(name, s) {
    t := StrReplace(s, "`r", "<CR>")
    t := StrReplace(t, "`n", "<LF>")
    log(name " len=" StrLen(s) " [" t "]")
}
log("version=" A_AhkVersion)
try show("span", CreateScript("Start:End"))
try show("func", CreateScript("TheFunc{}"))
try show("included_span", CreateScript("SpanStart:SpanEnd"))
try show("included_func", CreateScript("SpanFunc{}"))
log("end")
ExitApp
; L20 before the func
TheFunc(a, b) {
    return a + b
}
; L25 after the func
Start:
; L27 in the span
End:
; L29 after the end
return
