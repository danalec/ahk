#NoTrayIcon
#Include shape1-v1.ahk
#Include shape2-v1.ahk
#Include shape3-v1.ahk
#Include shape4-v1.ahk
; The shapes of the answers of `CreateScript` on the release of the v1-H: a
; function that a label follows at once, one that a blank line follows, one
; that two blank lines follow, one that another function follows and one at
; the end of its file; and three spans of two labels.
out := A_ScriptDir "\probe-h1-createscript-matrix.txt"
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
show("f0_own", CreateScript("F0{}"))
show("s0_own", CreateScript("S0:E0"))
show("f1_label", CreateScript("F1{}"))
show("s1", CreateScript("S1:E1"))
show("f2_blank", CreateScript("F2{}"))
show("s2_empty", CreateScript("S2:E2"))
show("f3_two_blanks", CreateScript("F3{}"))
show("s3_blank_before_end", CreateScript("S3:E3"))
show("f4_func", CreateScript("F4{}"))
show("f5_eof", CreateScript("F5{}"))
log("end")
ExitApp

F0(a)
{
	Return a
}
S0:
x := 0
E0:
