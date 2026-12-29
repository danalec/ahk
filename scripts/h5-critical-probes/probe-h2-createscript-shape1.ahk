#NoTrayIcon
out := A_ScriptDir "\probe-h2-createscript-shape1.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)
show(name, s) {
    t := StrReplace(s, "`r", "<CR>")
    t := StrReplace(t, "`n", "<LF>")
    log(name " len=" StrLen(s) " [" t "]")
}
log("version=" A_AhkVersion)
try show("f", CreateScript("F1{}"))
try show("s", CreateScript("S1:E1"))
log("end")
ExitApp

F1(a) {
    return a
}
S1:
x := 1
E1:
