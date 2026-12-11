#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v2-release\Compiler\v2\lib\NewThread.ahk
; The thread of the v2-H: the object of `NewThread`, the id and the title
; of the thread, what it answers, two threads and whether they share a
; global, and the end of a thread.
;
; The `Wait` is 0 here: with the default the library puts a line before
; the script of the thread, and the directives of that script stop being
; directives (measured in `probe-h2-handshake`). The calls that may throw
; an access violation are the last lines of the probe.
out := A_ScriptDir "\probe-h2-newthread.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("main: version=" A_AhkVersion " A_ThreadID=" A_ThreadID " A_MainThreadID=" A_MainThreadID " hwnd=" A_ScriptHwnd)
script := FileRead(A_ScriptDir "\h2-thread-script.ahk")
params := '"' A_ScriptDir '\probe-h2-thread-in.txt" p2 p3'
before := A_TickCount
t := NewThread(script, params, "The Title Of The Thread", 0)
log("main: NewThread took " (A_TickCount - before) " ms")
log("main: the file of the thread exists when the call answers: " (FileExist(A_ScriptDir "\probe-h2-thread-in.txt") ? "yes" : "no"))
log("main: isobject=" (IsObject(t) ? "yes" : "no"))
for key, value in t.OwnProps()
    log("key=[" key "] type=" Type(value) " text=" ((value is String) || (value is Number) ? value : ""))
log("main: ThreadID=" t.ThreadID)
log("main: ahkReady when the call answers=" t.ahkReady())
Sleep 500
log("main: ahkReady after 500 ms=" t.ahkReady())
log("main: ahkgetvar A_ThreadID=[" t.ahkgetvar("A_ThreadID", 0) "]")
log("main: ahkgetvar A_MainThreadID=[" t.ahkgetvar("A_MainThreadID", 0) "]")
log("main: ahkgetvar A_ScriptName=[" t.ahkgetvar("A_ScriptName", 0) "]")
log("main: ahkgetvar A_ScriptFullPath=[" t.ahkgetvar("A_ScriptFullPath", 0) "]")
log("main: ahkgetvar A_ScriptHwnd=[" t.ahkgetvar("A_ScriptHwnd", 0) "]")
log("main: ahkgetvar zz=[" t.ahkgetvar("zz", 0) "]")
log("main: ahkFunction f=[" t.ahkFunction("f", "1", "2") "]")
log("main: ahkFindFunc f=" t.ahkFindFunc("f"))
log("main: ahkassign zz=" t.ahkassign("zz", "7"))
log("main: ahkgetvar zz after the assign=[" t.ahkgetvar("zz", 0) "]")
log("main: ahkLabel mylabel=" t.ahkLabel("mylabel", 0))
Sleep 200
log("main: the file of the thread:")
log(FileRead(A_ScriptDir "\probe-h2-thread-in.txt"))

; A second thread, and whether a global crosses from one to the other.
second := NewThread(script, '"' A_ScriptDir '\probe-h2-thread-in2.txt"', "The Second Thread", 0)
log("second: ThreadID=" second.ThreadID " ready=" second.ahkReady())
Sleep 500
log("first: assign shared=" t.ahkassign("shared", "from the first"))
log("first: reads shared=[" t.ahkgetvar("shared", 0) "]")
log("second: reads shared=[" second.ahkgetvar("shared", 0) "]")
log("second: hwnd=[" second.ahkgetvar("A_ScriptHwnd", 0) "]")

; The end of a thread.
log("main: ahkterminate=" t.ahkterminate())
Sleep 400
log("main: ahkReady after the terminate=" t.ahkReady())
log("second: ready after the first is gone=" second.ahkReady())

; The last lines: the calls that may throw an access violation.
log("main: ahkgetvar novar=[" t.ahkgetvar("novar", 0) "]")
log("main: ahkFunction nofunc=[" t.ahkFunction("nofunc", "1") "]")
ExitApp
