#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v1-release\Compiler\Lib\AhkThread.ahk
; Two threads of the v1-H: every call of `AhkThread` loads a module of its
; own, so the two threads are two scripts. Whether a global of one is seen
; by the other is what the decision D6 (the `ObjShare`) has to know.
out := A_ScriptDir "\probe-h1-two.txt"
FileDelete, %out%
log(s) {
    global out
    FileAppend, %s%`n, %out%
}

log("main: before")
first := AhkThread("#Persistent`n#NoTrayIcon", "", 0)
second := AhkThread("#Persistent`n#NoTrayIcon", "", 0)
log("first: hThread=" first.hThread " ready=" first.ahkReady())
log("second: hThread=" second.hThread " ready=" second.ahkReady())
Sleep 300
log("first: hwnd=[" first.ahkgetvar("A_ScriptHwnd", 0, 0) "]")
log("second: hwnd=[" second.ahkgetvar("A_ScriptHwnd", 0, 0) "]")
log("first: assign shared=" first.ahkassign("shared", "from the first"))
log("first: reads shared=[" first.ahkgetvar("shared", 0, 0) "]")
log("second: reads shared=[" second.ahkgetvar("shared", 0, 0) "]")
log("second: assign own=" second.ahkassign("own", "from the second"))
log("first: reads own=[" first.ahkgetvar("own", 0, 0) "]")
log("first: terminate=" first.ahkTerminate(0) " ready after=" first.ahkReady())
log("second: ready after the first is gone=" second.ahkReady())
log("second: terminate=" second.ahkTerminate(0))
ExitApp
