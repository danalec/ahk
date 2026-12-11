#NoTrayIcon
; `CreateScript` on the release of the v2-H, called as a function of a
; script: a text that is neither a span of labels nor a function of the
; script itself.
out := A_ScriptDir "\probe-h2-createscript.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
try {
    s := CreateScript("x := 1")
    log("len -> " StrLen(s) " text=[" s "]")
} catch as e {
    log("call failed -> " e.Message)
}
try {
    t := CreateScript("x := 1`ny := 2")
    log("len2 -> " StrLen(t) " text2=[" t "]")
} catch as e2 {
    log("call2 failed -> " e2.Message)
}
ExitApp
