#NoTrayIcon
; The lines `CreateScript` answers on the release of the v1-H: every line of
; the script is numbered in a comment, so that the answer says which lines
; the span of two labels and the function take.
out := A_ScriptDir "\probe-h1-createscript-lines.txt"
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
show("span", CreateScript("Start:End"))
show("func", CreateScript("TheFunc{}"))
show("included_span", CreateScript("SpanStart:SpanEnd"))
show("included_func", CreateScript("SpanFunc{}"))
log("end")
ExitApp
; L19 before the func
TheFunc(a, b)
{
	Return a + b
}
; L24 after the func
Start:
; L26 in the span
End:
; L28 after the end
Return
