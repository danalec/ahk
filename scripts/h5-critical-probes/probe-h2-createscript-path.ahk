#NoTrayIcon
; The second and the third parameter of `CreateScript` on the release of the
; v2-H: the path of the script the span is read from, and the password.
out := A_ScriptDir "\probe-h2-createscript-path.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)
show(name, s) {
    t := StrReplace(s, "`r", "<CR>")
    t := StrReplace(t, "`n", "<LF>")
    log(name " len=" StrLen(s) " [" t "]")
}

log("version=" A_AhkVersion)
try show("span_own_path", CreateScript("Start:End", A_ScriptFullPath))
try show("span_other_path", CreateScript("SpanStart:SpanEnd", A_ScriptDir "\span-source.ahk"))
try show("func_other_path", CreateScript("SpanFunc{}", A_ScriptDir "\span-source.ahk"))
try show("text_with_path", CreateScript("x := 1", A_ScriptFullPath))
try show("text_with_password", CreateScript("x := 1", "", "secret"))
try show("span_with_password", CreateScript("Start:End", A_ScriptFullPath, "secret"))
log("end")
ExitApp

Start:
log("in the span")
End:
return
