#NoTrayIcon
out := A_ScriptDir "\probe-h1-createscript-shape3.txt"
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
show("f", CreateScript("F3{}"))
show("s", CreateScript("S3:E3"))
log("end")
ExitApp

F3(a)
{
	Return a
}


S3:
y := 2
z := 3

E3:
