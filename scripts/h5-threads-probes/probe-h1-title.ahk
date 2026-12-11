#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v1-release\Compiler\Lib\AhkThread.ahk
; `AhkThread` of the v1-H with a title in the place of `IsFile`.
out := A_ScriptDir "\probe-h1-title.txt"
FileDelete, %out%
log(s) {
    global out
    FileAppend, %s%`n, %out%
}

log("main: before")
title := AhkThread("FileAppend, title`n, " A_ScriptDir "\probe-h1-title-in.txt", "", "The Title")
log("title in the third place: isobject=" (IsObject(title) ? "yes" : "no") " hThread=[" (title.HasKey("hThread") ? title.hThread : "absent") "] ahkReady=[" title.ahkReady() "]")
log("main: after")
ExitApp
