#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v2-release\Compiler\v2\lib\NewThread.ahk
; The `Wait` of `NewThread` of the v2-H with a bounded time: the library puts
; `SetEvent(<handle>)` before the script of the thread and waits for it for
; `w` milliseconds. A thread whose script does not load never runs that line,
; so the call answers when the wait ends and the thread never began.
out := A_ScriptDir "\probe-h2-wait-bounded.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

before := A_TickCount
good := NewThread('FileAppend("x", "' A_ScriptDir '\probe-h2-wait-bounded-in.txt")', "", "The Good", 3000)
log("good: the call took " (A_TickCount - before) " ms")
log("good: ThreadID=" good.ThreadID)
log("good: the file of the thread exists when the call answers: " (FileExist(A_ScriptDir "\probe-h2-wait-bounded-in.txt") ? "yes" : "no"))
before := A_TickCount
bad := NewThread("this is not a command", "", "The Bad", 1000)
log("bad: the call took " (A_TickCount - before) " ms")
log("bad: ThreadID=" bad.ThreadID)
ExitApp
