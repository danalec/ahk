#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v2-release\Compiler\v2\lib\ThreadObj.ahk
; What a thread sees of the parent it was made by: `A_ParentThread` of the
; v2-H, read in the thread itself.
out := A_ScriptDir "\d6-parentthread.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

pzz := 5
pf(a, b) => "parent " a "|" b

log("main: before")
script := FileRead(A_ScriptDir "\d6-parentthread-script.ahk")
t := ThreadObj(script, '"' A_ScriptDir '\d6-parentthread-in.txt"', "The Title Of The Parent")
log("main: isobject=" (IsObject(t) ? "yes" : "no"))
; The main thread has no A_ParentThread of its own.
try log("main: A_ParentThread isobject=" (IsObject(A_ParentThread) ? 1 : 0))
catch as e
    log("main: A_ParentThread isobject failed -> " e.Message)
Sleep 1500
log("main: the file of the thread:")
try log(FileRead(A_ScriptDir "\d6-parentthread-in.txt"))
catch as e
    log("main: the file of the thread could not be read: " e.Message)
ExitApp
