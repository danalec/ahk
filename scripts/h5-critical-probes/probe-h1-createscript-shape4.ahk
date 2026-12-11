#NoTrayIcon
out := A_ScriptDir "\probe-h1-createscript-shape4.txt"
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
show("f4", CreateScript("F4{}"))
show("f5", CreateScript("F5{}"))
log("end")
ExitApp

F4(a)
{
	Return a
}
F5(b)
{
	Return b
}
