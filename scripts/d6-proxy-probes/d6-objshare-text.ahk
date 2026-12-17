#NoTrayIcon
; `ObjShare` of the v2-H with a value that is neither an object nor the
; number of a marshalled object: the library answers with a message box,
; which the launcher reads from the desktop of the probe.
out := A_ScriptDir "\d6-objshare-text.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("main: before the ObjShare of a text")
try {
    o := ObjShare("x")
    log("main: ObjShare(text) -> type=" Type(o) " isobject=" (IsObject(o) ? 1 : 0))
} catch as e {
    log("main: ObjShare(text) failed -> " e.Message)
}
log("main: after the ObjShare of a text")
ExitApp
