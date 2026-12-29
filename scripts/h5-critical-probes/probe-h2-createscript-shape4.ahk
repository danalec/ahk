#NoTrayIcon
out := A_ScriptDir "\probe-h2-createscript-shape4.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)
show(name, s) {
    t := StrReplace(s, "`r", "<CR>")
    t := StrReplace(t, "`n", "<LF>")
    log(name " len=" StrLen(s) " [" t "]")
}
log("version=" A_AhkVersion)
try show("f4", CreateScript("F4{}"))
try show("f5", CreateScript("F5{}"))
log("end")
ExitApp

F4(a) {
    return a
}
F5(b) {
    return b
}
