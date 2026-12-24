#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v2-release\Compiler\v2\lib\ThreadObj.ahk
; `ThreadObj` of the v2-H: what it answers, and what the thread it made
; sees. The library calls the export `NewThread` of the module of the
; script with three lines of its own in front of the script (they share
; the object of the parent with `ObjShare` and signal the event), waits
; one second for the thread to write the pointer of the shared object,
; and answers that object or the empty text.
;
; The answer is looked at with `IsObject` alone: reading the type of the
; object it answers hung the caller in the first run of this probe.
out := A_ScriptDir "\probe-h2-threadobj.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("main: before")
script := FileRead(A_ScriptDir "\h2-threadobj-script.ahk")
params := '"' A_ScriptDir '\probe-h2-threadobj-in.txt"'
before := A_TickCount
answer := ThreadObj(script, params, "The Title Of The ThreadObj")
log("main: ThreadObj took " (A_TickCount - before) " ms")
log("main: isobject=" (IsObject(answer) ? "yes" : "no"))
log("main: the file of the thread exists: " (FileExist(A_ScriptDir "\probe-h2-threadobj-in.txt") ? "yes" : "no"))
Sleep 600
log("main: the file of the thread:")
try {
    log(FileRead(A_ScriptDir "\probe-h2-threadobj-in.txt"))
} catch as e {
    log("the file of the thread could not be read: " e.Message)
}
ExitApp
