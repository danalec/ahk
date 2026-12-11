#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v2-release\Compiler\v2\lib\NewThread.ahk
; The default `Wait` of `NewThread` of the v2-H (0xFFFFFFFF) with a script
; that does not load: the caller waits for the line the thread never runs, so
; the line after the call is never written and the launcher kills the probe at
; the timeout.
out := A_ScriptDir "\probe-h2-wait-forever.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("main: before the call")
t := NewThread("this is not a command", "", "The Worse")
log("main: after the call")
ExitApp
