#NoTrayIcon
out := A_ScriptDir "\probe-h1-createscript-shape2.txt"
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
show("f", CreateScript("F2{}"))
show("s", CreateScript("S2:E2"))
log("end")
ExitApp

F2(a)
{
	Return a
}

S2:
E2:
