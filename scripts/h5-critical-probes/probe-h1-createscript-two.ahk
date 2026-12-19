#NoTrayIcon
; `CreateScript` on the release of the v1-H with two arguments: the probe says
; how far it went before the call.
out := A_ScriptDir "\probe-h1-createscript-two.txt"
FileDelete, %out%
log(s) {
    global out
    FileAppend, %s%`n, %out%
}

log("version=" A_AhkVersion)
s := CreateScript("Start:End", A_ScriptFullPath)
log("two=" StrLen(s))
log("end")
ExitApp

Start:
FileAppend, % "in the span`n", %out%
End:
Return
