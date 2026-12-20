#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v1-release\Compiler\Lib\AhkThread.ahk
; The errors of a thread of the v1-H: a text that does not load and a file
; that is not there. The answers are logged one by one, so that a thread
; that shows a box and hangs the process leaves the lines before it.
out := A_ScriptDir "\probe-h1-error.txt"
FileDelete, %out%
log(s) {
    global out
    FileAppend, %s%`n, %out%
}

log("main: before")
missing := AhkThread(A_ScriptDir "\no-such-file.ahk", "", 1)
log("missing file: hThread=" (missing.HasKey("hThread") ? missing.hThread : "absent") " ahkReady=" missing.ahkReady())
Sleep 300
log("missing file: version=[" missing.ahkgetvar("A_AhkVersion", 0, 0) "] hwnd=[" missing.ahkgetvar("A_ScriptHwnd", 0, 0) "]")
log("main: before the text that does not load")
bad := AhkThread("this is not a command", "", 0)
log("bad text: hThread=" (bad.HasKey("hThread") ? bad.hThread : "absent") " ahkReady=" bad.ahkReady())
Sleep 300
log("bad text: version=[" bad.ahkgetvar("A_AhkVersion", 0, 0) "] hwnd=[" bad.ahkgetvar("A_ScriptHwnd", 0, 0) "]")
ExitApp
