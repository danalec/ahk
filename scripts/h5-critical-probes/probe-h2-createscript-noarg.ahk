#NoTrayIcon
out := A_ScriptDir "\probe-h2-createscript-noarg.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)
log("version=" A_AhkVersion)
try {
    s := CreateScript()
    log("noarg len=" StrLen(s))
} catch as e {
    log("noarg failed -> " e.Message)
}
log("end")
ExitApp