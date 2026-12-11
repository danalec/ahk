#NoTrayIcon
out := A_ScriptDir "\probe-h1-createscript-shape1.txt"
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
show("f", CreateScript("F1{}"))
show("s", CreateScript("S1:E1"))
log("end")
ExitApp

F1(a)
{
	Return a
}
S1:
x := 1
E1:
