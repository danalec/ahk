#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v2-release\Compiler\v2\lib\ThreadObj.ahk
; What the answer of `ThreadObj` is: its type, its keys, and what the keys of
; the thread script are. Reading the type of the answer hung the caller in an
; earlier round, so this probe is its own process.
out := A_ScriptDir "\d6-threadobj-type.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("main: before")
script := FileRead(A_ScriptDir "\d6-thread-script.ahk")
t := ThreadObj(script, '"' A_ScriptDir '\d6-threadobj-type-in.txt"', "The Title Of The Type")
log("main: isobject=" (IsObject(t) ? "yes" : "no"))
try log("main: Type(t)=" Type(t))
catch as e
    log("main: Type(t) failed -> " e.Message)
try {
    keys := ""
    for key, value in t
        keys .= "[" key "]"
    log("main: the keys of the answer -> " keys)
} catch as e {
    log("main: the keys of the answer failed -> " e.Message)
}
try log("main: t.HasMethod(Call) -> " t.HasMethod("Call"))
catch as e
    log("main: t.HasMethod(Call) failed -> " e.Message)
try log("main: t.HasProp(tzz) -> " t.HasProp("tzz"))
catch as e
    log("main: t.HasProp(tzz) failed -> " e.Message)
Sleep 300
ExitApp
