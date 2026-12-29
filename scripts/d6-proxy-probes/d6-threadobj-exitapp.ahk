#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v2-release\Compiler\v2\lib\ThreadObj.ahk
; `ExitApp` of the object `ThreadObj` answers: whose script does it end? The
; answers of the object are read again after the call, so that a thread that
; ended is told from a thread that goes on.
out := A_ScriptDir "\d6-threadobj-exitapp.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("main: before")
script := FileRead(A_ScriptDir "\d6-thread-script.ahk")
t := ThreadObj(script, '"' A_ScriptDir '\d6-threadobj-exitapp-in.txt"', "The Title Of The Exit")
log("main: isobject=" (IsObject(t) ? "yes" : "no"))
log("main: before the ExitApp of the object")
try log("main: t.ExitApp() -> " t.ExitApp())
catch as e
    log("main: t.ExitApp() failed -> " e.Message)
log("main: after the ExitApp of the object")
Sleep 900
try log("main: t.tzz after the ExitApp -> " t.tzz)
catch as e
    log("main: t.tzz after the ExitApp failed -> " e.Message)
try log("main: ThreadObj(t) after the ExitApp -> " ThreadObj(t))
catch as e
    log("main: ThreadObj(t) after the ExitApp failed -> " e.Message)
log("main: the end of the script")
ExitApp
