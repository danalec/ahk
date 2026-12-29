#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v1-release\Compiler\Lib\AhkThread.ahk
; The thread of the v1-H that runs a file: the third parameter of the
; library is `IsFile`, and the thread reports its own script name.
out := A_ScriptDir "\probe-h1-file.txt"
FileDelete, %out%
log(s) {
    global out
    FileAppend, %s%`n, %out%
}

log("main: before the thread of a file")
t := AhkThread(A_ScriptDir "\h1-file-script.ahk", A_ScriptDir "\probe-h1-file-in.txt p2", 1)
log("main: hThread=" (t.HasKey("hThread") ? t.hThread : "absent"))
Sleep 600
log("main: ahkgetvar A_ScriptName=[" t.ahkgetvar("A_ScriptName", 0, 0) "]")
log("main: ahkgetvar A_ScriptFullPath=[" t.ahkgetvar("A_ScriptFullPath", 0, 0) "]")
log("main: ahkgetvar A_ScriptHwnd=[" t.ahkgetvar("A_ScriptHwnd", 0, 0) "]")
FileRead, seen, %A_ScriptDir%\probe-h1-file-in.txt
log("main: the file of the thread:")
log(seen)
log("main: ahkReady=" t.ahkReady())
log("main: ahkTerminate=" t.ahkTerminate(0))
ExitApp
