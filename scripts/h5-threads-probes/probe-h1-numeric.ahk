#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v1-release\Compiler\Lib\AhkThread.ahk
; What the library of the v1-H does with the first parameter: a thread is
; started only when the script is not a number (`If !(s+0!="" || s=0)`).
; The object of a call that starts no thread is the exports of a module
; that runs nothing.
out := A_ScriptDir "\probe-h1-numeric.txt"
FileDelete, %out%
log(s) {
    global out
    FileAppend, %s%`n, %out%
}

log("main: before")
zero := AhkThread(0)
log("zero: hThread=" (zero.HasKey("hThread") ? zero.hThread : "absent") " ahkReady=" zero.ahkReady() " version=[" zero.ahkgetvar("A_AhkVersion", 0, 0) "]")
five := AhkThread("5")
log("five: hThread=" (five.HasKey("hThread") ? five.hThread : "absent") " ahkReady=" five.ahkReady())
none := AhkThread()
log("none: hThread=" (none.HasKey("hThread") ? none.hThread : "absent") " ahkReady=" none.ahkReady())
empty := AhkThread("#Persistent`n#NoTrayIcon", "", 0)
log("empty: hThread=" (empty.HasKey("hThread") ? empty.hThread : "absent") " ahkReady=" empty.ahkReady())
Sleep 300
log("empty: hwnd=[" empty.ahkgetvar("A_ScriptHwnd", 0, 0) "] version=[" empty.ahkgetvar("A_AhkVersion", 0, 0) "]")
log("empty: ahkTerminate=" empty.ahkTerminate(0))
ExitApp
