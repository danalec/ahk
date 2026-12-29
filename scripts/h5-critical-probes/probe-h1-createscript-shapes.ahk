#NoTrayIcon
; The exact shape of the answers of `CreateScript` on the release of the
; v1-H: the text it is given, and the span of two labels and the function of
; the script itself, with every line break written out.
out := A_ScriptDir "\probe-h1-createscript-shapes.txt"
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
show("empty", CreateScript(""))
show("one", CreateScript("x := 1"))
show("one_nl", CreateScript("x := 1`n"))
show("two", CreateScript("x := 1`ny := 2"))
show("two_nl", CreateScript("x := 1`ny := 2`n"))
show("span", CreateScript("Start:End"))
show("func", CreateScript("TheFunc{}"))
log("end")
ExitApp

TheFunc(a, b)
{
	Return a + b
}

Start:
FileAppend, % "in the span`n", %out%
End:
Return
