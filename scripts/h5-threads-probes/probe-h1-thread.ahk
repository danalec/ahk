#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v1-release\Compiler\Lib\AhkThread.ahk
; The thread of the v1-H: the shape of the object of `AhkThread`, what the
; thread answers, what the exports of the object answer about it, and the
; end of the thread. The thread runs `h1-thread-script.ahk`, which writes
; what it sees to the file of the first parameter and stays alive.
out := A_ScriptDir "\probe-h1-thread.txt"
FileDelete, %out%
log(s) {
    global out
    FileAppend, %s%`n, %out%
}

log("main: version=" A_AhkVersion " hwnd=" A_ScriptHwnd " ostid=" DllCall("GetCurrentThreadId"))
FileRead, script, %A_ScriptDir%\h1-thread-script.ahk
log("main: the text of the thread is " StrLen(script) " letters")
params := A_ScriptDir "\probe-h1-thread-in.txt p2 p3"
before := A_TickCount
t := AhkThread(script, params, 0)
log("main: AhkThread took " (A_TickCount - before) " ms")
log("main: the file of the thread exists when the call answers: " (FileExist(A_ScriptDir "\probe-h1-thread-in.txt") ? "yes" : "no"))
log("main: isobject=" (IsObject(t) ? "yes" : "no"))
for key, value in t
    log("key=[" key "] object=" (IsObject(value) ? "yes" : "no") " text=" (IsObject(value) ? "" : value))
log("main: hThread=" (t.HasKey("hThread") ? t.hThread : "absent"))
Sleep 500
log("main: ahkgetvar A_AhkVersion=[" t.ahkgetvar("A_AhkVersion", 0, 0) "]")
log("main: ahkgetvar A_ThreadID=[" t.ahkgetvar("A_ThreadID", 0, 0) "]")
log("main: ahkgetvar zz=[" t.ahkgetvar("zz", 0, 0) "]")
log("main: ahkgetvar novar=[" t.ahkgetvar("novar", 0, 0) "]")
log("main: ahkFunction f=[" t.ahkFunction("f", "1", "2") "]")
log("main: ahkFunction nofunc=[" t.ahkFunction("nofunc", "1") "]")
log("main: ahkFindFunc f=" t.ahkFindFunc("f"))
log("main: ahkFindFunc nofunc=" t.ahkFindFunc("nofunc"))
log("main: ahkFindLabel mylabel=" t.ahkFindLabel("mylabel"))
log("main: ahkassign zz 7=" t.ahkassign("zz", "7"))
log("main: ahkgetvar zz after assign=[" t.ahkgetvar("zz", 0, 0) "]")
Sleep 400
FileRead, seen, %A_ScriptDir%\probe-h1-thread-in.txt
log("main: the file of the thread:" )
log(seen)
log("main: ahkLabel mylabel=" t.ahkLabel("mylabel", 0, 0))
Sleep 200
log("main: ahkReady=" t.ahkReady())
log("main: ahkIsUnicode=" t.ahkIsUnicode())
log("main: ahkTerminate=" t.ahkTerminate(0))
Sleep 400
log("main: ahkReady after the terminate=" t.ahkReady())
ExitApp
