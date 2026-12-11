#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v2-release\Compiler\v2\lib\NewThread.ahk
; The errors and the ends of a thread of the v2-H. The calls that may
; throw an access violation (the exports of an object whose thread is not
; there) are the last lines of the probe, so that the answers before them
; are in the file when the process dies.
out := A_ScriptDir "\probe-h2-errors.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("main: before")
; A thread whose script ends by itself.
first := NewThread('FileAppend("ended", "' A_ScriptDir '\probe-h2-errors-in.txt")', "", "The First", 0)
log("first: ThreadID=" first.ThreadID " ready when it answers=" first.ahkReady())
Sleep 700
log("first: the file of the thread exists: " (FileExist(A_ScriptDir "\probe-h2-errors-in.txt") ? "yes" : "no"))
; A thread whose script does not load.
second := NewThread("this is not a command", "", "The Second", 0)
log("second: ThreadID=" second.ThreadID)
; The empty script: the export takes `Persistent` for it.
third := NewThread("", "", "The Third", 0)
log("third: ThreadID=" third.ThreadID)
Sleep 700
; The two shapes of the integer first parameter.
try {
    log("close the windows of the second: " NewThread(second.ThreadID, 0))
} catch as e {
    log("close the windows of the second failed: " e.Message)
}
try {
    log("terminate the second: " NewThread(second.ThreadID, ""))
} catch as e {
    log("terminate the second failed: " e.Message)
}
try {
    log("terminate the third: " NewThread(third.ThreadID, ""))
} catch as e {
    log("terminate the third failed: " e.Message)
}
; What a thread that ended by itself answers: the last lines, on purpose.
log("first: ahkReady after it ended=" first.ahkReady())
log("first: ahkgetvar A_AhkVersion=[" first.ahkgetvar("A_AhkVersion", 0) "]")
ExitApp
