#NoTrayIcon
out := A_ScriptDir "\probe-h2-createscript-names.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)
show(name, s) {
    t := StrReplace(s, "`r", "<CR>")
    t := StrReplace(t, "`n", "<LF>")
    log(name " len=" StrLen(s) " [" t "]")
}
log("version=" A_AhkVersion)
try show("noarg", CreateScript())
try show("lower_func", CreateScript("thefunc{}"))
try show("lower_span", CreateScript("start:end"))
log("end")
ExitApp

TheFunc(a, b) {
    return a + b
}
Start:
log("in the span")
End:
return