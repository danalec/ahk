#NoTrayIcon
; What the release of the v2-H holds as a function of a script among the
; names the probes of the counter and of the turn-taking need: a name that is
; neither a function nor a variable answers the error of the read.
out := A_ScriptDir "\probe-h2-caps.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("version=" A_AhkVersion)
for name in ["EnterCriticalSection", "LeaveCriticalSection", "TryEnterCriticalSection", "InitializeCriticalSection", "DeleteCriticalSection", "ObjPtr", "TlsThread", "NewThread"] {
    try {
        value := %name%
        log(name ": read -> type=" Type(value))
    } catch as e {
        log(name ": read failed -> " e.Message)
    }
}
ExitApp
