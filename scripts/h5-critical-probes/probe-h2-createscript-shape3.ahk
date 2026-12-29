#NoTrayIcon
out := A_ScriptDir "\probe-h2-createscript-shape3.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)
show(name, s) {
    t := StrReplace(s, "`r", "<CR>")
    t := StrReplace(t, "`n", "<LF>")
    log(name " len=" StrLen(s) " [" t "]")
}
log("version=" A_AhkVersion)
try show("f", CreateScript("F3{}"))
try show("s", CreateScript("S3:E3"))
log("end")
ExitApp

F3(a) {
    return a
}


S3:
y := 2
z := 3

E3:
