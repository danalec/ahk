#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v2-release\Compiler\v2\lib\NewThread.ahk
; Two threads of the v2-H, and whether a global of one is seen by the
; other. The global is set through `ahkFunction`, because `ahkassign` into
; a thread of the v2-H hangs the caller (measured in
; `probe-h2-newthread`).
out := A_ScriptDir "\probe-h2-two.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

script := FileRead(A_ScriptDir "\h2-two-script.ahk")
first := NewThread(script, '"' A_ScriptDir '\probe-h2-two-in1.txt"', "The First", 0)
second := NewThread(script, '"' A_ScriptDir '\probe-h2-two-in2.txt"', "The Second", 0)
log("first: ThreadID=" first.ThreadID " ready=" first.ahkReady())
log("second: ThreadID=" second.ThreadID " ready=" second.ahkReady())
Sleep 700
log("first: sets the global through ahkFunction=[" first.ahkFunction("setglobal", "from the first") "]")
log("first: reads shared=[" first.ahkgetvar("shared", 0) "]")
log("second: reads shared=[" second.ahkgetvar("shared", 0) "]")
log("first: reads zz=[" first.ahkgetvar("zz", 0) "]")
log("second: reads zz=[" second.ahkgetvar("zz", 0) "]")
log("main: the two threads of the main: A_ThreadID=" A_ThreadID " A_MainThreadID=" A_MainThreadID)
ExitApp
