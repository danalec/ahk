#NoTrayIcon
out := A_ScriptDir "\probe-h1-createscript-eofblank.txt"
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
show("f", CreateScript("FE{}"))
log("end")
ExitApp
FE(a)
{
	Return a
}

