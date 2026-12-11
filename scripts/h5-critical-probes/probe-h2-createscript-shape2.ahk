#NoTrayIcon
out := A_ScriptDir "\probe-h2-createscript-shape2.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)
show(name, s) {
    t := StrReplace(s, "`r", "<CR>")
    t := StrReplace(t, "`n", "<LF>")
    log(name " len=" StrLen(s) " [" t "]")
}
log("version=" A_AhkVersion)
try show("f", CreateScript("F2{}"))
try show("s", CreateScript("S2:E2"))
log("end")
ExitApp

F2(a) {
    return a
}

S2:
E2:
