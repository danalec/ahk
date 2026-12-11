#NoTrayIcon
#Include span-source-v1.ahk
out := A_ScriptDir "\probe-h1-createscript-include.txt"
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
show("included_span", CreateScript("SpanStart:SpanEnd"))
show("included_func", CreateScript("SpanFunc{}"))
log("end")
ExitApp