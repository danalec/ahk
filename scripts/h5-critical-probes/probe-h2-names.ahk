#NoTrayIcon
; The three names of this round on the release of the v2-H, read without any
; library included by hand and nothing called: in the v2 a name of a function
; that is read as a value is a `Func`, a name that is neither a function nor
; a variable answers the error of the read.
out := A_ScriptDir "\probe-h2-names.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
for name in ["CriticalSection", "CriticalObject", "CreateScript", "ObjShare", "ThreadObj", "NewThread", "DynaRun"] {
    try {
        value := %name%
        log(name ": read -> type=" Type(value))
    } catch as e {
        log(name ": read failed -> " e.Message)
    }
}
ExitApp
