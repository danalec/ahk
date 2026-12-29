#NoTrayIcon
out := A_ScriptDir "\probe-h2-createscript-eofnonl.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)
show(name, s) {
    t := StrReplace(s, "`r", "<CR>")
    t := StrReplace(t, "`n", "<LF>")
    log(name " len=" StrLen(s) " [" t "]")
}
log("version=" A_AhkVersion)
try show("f", CreateScript("FF{}"))
log("end")
ExitApp
FF(a) {
    return a
}