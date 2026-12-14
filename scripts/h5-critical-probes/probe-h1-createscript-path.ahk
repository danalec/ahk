#NoTrayIcon
; The second and the third parameter of `CreateScript` on the release of the
; v1-H: the path of the script the span is read from, and the password.
out := A_ScriptDir "\probe-h1-createscript-path.txt"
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
show("span_own_path", CreateScript("Start:End", A_ScriptFullPath))
show("span_other_path", CreateScript("SpanStart:SpanEnd", A_ScriptDir "\span-source.ahk"))
show("func_other_path", CreateScript("SpanFunc{}", A_ScriptDir "\span-source.ahk"))
show("text_with_path", CreateScript("x := 1", A_ScriptFullPath))
show("text_with_password", CreateScript("x := 1", "", "secret"))
show("span_with_password", CreateScript("Start:End", A_ScriptFullPath, "secret"))
log("end")
ExitApp

Start:
FileAppend, % "in the span`n", %out%
End:
Return
