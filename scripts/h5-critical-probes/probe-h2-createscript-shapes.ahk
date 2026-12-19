#NoTrayIcon
; The exact shape of the answers of `CreateScript` on the release of the
; v2-H: the text it is given, and the span of two labels and the function of
; the script itself, with every line break written out.
out := A_ScriptDir "\probe-h2-createscript-shapes.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)
show(name, s) {
    t := StrReplace(s, "`r", "<CR>")
    t := StrReplace(t, "`n", "<LF>")
    log(name " len=" StrLen(s) " [" t "]")
}

log("version=" A_AhkVersion)
try show("empty", CreateScript(""))
try show("one", CreateScript("x := 1"))
try show("one_nl", CreateScript("x := 1`n"))
try show("two", CreateScript("x := 1`ny := 2"))
try show("two_nl", CreateScript("x := 1`ny := 2`n"))
try show("span", CreateScript("Start:End"))
try show("func", CreateScript("TheFunc{}"))
log("end")
ExitApp

TheFunc(a, b) {
    return a + b
}

Start:
log("in the span")
End:
return
