#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v2-release\Compiler\v2\lib\NewThread.ahk
; The handshake of the `Wait` of `NewThread` of the v2-H: with the default
; `Wait` (0xFFFFFFFF) the library puts `SetEvent(<handle>)` before the
; script of the thread and waits for it without an end, so the parent
; answers when the thread ran its first line -- and a script that begins
; with a directive does not load in the thread, and the parent waits for
; ever (measured in the first run of `probe-h2-newthread`).
out := A_ScriptDir "\probe-h2-handshake.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

script := FileRead(A_ScriptDir "\h2-handshake-script.ahk")
params := '"' A_ScriptDir '\probe-h2-handshake-in.txt"'
before := A_TickCount
t := NewThread(script, params, "The Handshake Thread")
log("main: NewThread took " (A_TickCount - before) " ms")
log("main: the file of the thread exists when the call answers: " (FileExist(A_ScriptDir "\probe-h2-handshake-in.txt") ? "yes" : "no"))
log("main: ThreadID=" t.ThreadID)
log("main: ahkReady=" t.ahkReady())
Sleep 1200
log("main: the file of the thread after the sleep:")
log(FileRead(A_ScriptDir "\probe-h2-handshake-in.txt"))
log("main: ahkterminate=" t.ahkterminate())
ExitApp
