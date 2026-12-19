#NoTrayIcon
#Include shape1.ahk
#Include shape2.ahk
#Include shape3.ahk
#Include shape4.ahk
; The shapes of the answers of `CreateScript` on the release of the v2-H: a
; function that a label follows at once, one that a blank line follows, one
; that two blank lines follow, one that another function follows and one at
; the end of its file; and three spans of two labels.
out := A_ScriptDir "\probe-h2-createscript-matrix.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)
show(name, s) {
    t := StrReplace(s, "`r", "<CR>")
    t := StrReplace(t, "`n", "<LF>")
    log(name " len=" StrLen(s) " [" t "]")
}
log("version=" A_AhkVersion)
try show("f0_own", CreateScript("F0{}"))
try show("s0_own", CreateScript("S0:E0"))
try show("f1_label", CreateScript("F1{}"))
try show("s1", CreateScript("S1:E1"))
try show("f2_blank", CreateScript("F2{}"))
try show("s2_empty", CreateScript("S2:E2"))
try show("f3_two_blanks", CreateScript("F3{}"))
try show("s3_blank_before_end", CreateScript("S3:E3"))
try show("f4_func", CreateScript("F4{}"))
try show("f5_eof", CreateScript("F5{}"))
log("end")
ExitApp

F0(a) {
    return a
}
S0:
x := 0
E0:
