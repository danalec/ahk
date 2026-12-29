#NoTrayIcon
; The names of the phase H5 on the release of the v2-H, read without the
; library included by hand. In the v2 a name of a function that is read as
; a value is a Func object (and a class is a Class), a variable that was
; never assigned answers the error of a variable, and a name that is
; neither answers the error of the read. Nothing is called here: a call of
; `NewThread` with no argument starts a thread whose script does not load,
; and the `Wait` of the library would then never be answered.
out := A_ScriptDir "\probe-h2-names.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("main: version=" A_AhkVersion)
for name in ["AhkThread", "AhkExported", "NewThread", "ThreadObj", "ObjShare", "CriticalSection", "A_ThreadID", "A_MainThreadID", "A_ParentThread", "A_ScriptHwnd"] {
    try {
        value := %name%
        log(name ": read -> type=" Type(value) " text=" ((value is String) || (value is Number) ? value : ""))
    } catch as e {
        log(name ": read failed -> " e.Message)
    }
}
ExitApp
