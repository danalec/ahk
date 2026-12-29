#NoTrayIcon
; `CreateScript` on the release of the v2-H when it is asked for a function
; of the script itself (`Func{}`) and for a span of two labels (`a:b`): the
; library reads the file of the script.
out := A_ScriptDir "\probe-h2-createscript-func.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
try {
    s := CreateScript("TheFunc{}")
    log("func=[" s "]")
} catch as e {
    log("func failed -> " e.Message)
}
try {
    t := CreateScript("Start:End")
    log("span=[" t "]")
} catch as e2 {
    log("span failed -> " e2.Message)
}
log("end")
ExitApp

TheFunc(a, b) {
    return a + b
}

Start:
log("in the span")
End:
return
