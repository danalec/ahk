#NoTrayIcon
out := A_ScriptDir "\probe-h1-createscript-names.txt"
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
show("noarg", CreateScript())
show("lower_func", CreateScript("thefunc{}"))
show("lower_span", CreateScript("start:end"))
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