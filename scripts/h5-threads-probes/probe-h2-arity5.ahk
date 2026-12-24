#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v2-release\Compiler\v2\lib\NewThread.ahk
; `NewThread` of the v2-H with the five parameters of its page.
out := A_ScriptDir "\probe-h2-arity5.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("main: before")
t := NewThread("Persistent", "", "The Title", 0, "")
log("five: isobject=" (IsObject(t) ? "yes" : "no") " ThreadID=" t.ThreadID " ready=" t.ahkReady())
ExitApp
