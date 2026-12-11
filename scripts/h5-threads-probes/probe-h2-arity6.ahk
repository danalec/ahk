#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v2-release\Compiler\v2\lib\NewThread.ahk
; `NewThread` of the v2-H with one parameter more than its page writes.
out := A_ScriptDir "\probe-h2-arity6.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("main: before")
t := NewThread("Persistent", "", "The Title", 0, "", "one more")
log("six: isobject=" (IsObject(t) ? "yes" : "no") " ThreadID=" t.ThreadID)
ExitApp
