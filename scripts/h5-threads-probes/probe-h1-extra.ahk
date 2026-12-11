#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v1-release\Compiler\Lib\AhkThread.ahk
; What the library of the v1-H does with a first parameter that is not a
; script, with the empty text, with a text that begins with a number, and
; with a title in the place of `IsFile`.
out := A_ScriptDir "\probe-h1-extra.txt"
FileDelete, %out%
log(s) {
    global out
    FileAppend, %s%`n, %out%
}

log("main: before")
empty := AhkThread("")
log("empty text: hThread=" (empty.HasKey("hThread") ? empty.hThread : "absent") " ahkReady=" empty.ahkReady())
digits := AhkThread("5abc")
log("5abc: hThread=" (digits.HasKey("hThread") ? digits.hThread : "absent") " ahkReady=" digits.ahkReady())
title := AhkThread("FileAppend, title`n, " A_ScriptDir "\probe-h1-extra-in.txt", "", "The Title")
log("title in the third place: isobject=" (IsObject(title) ? "yes" : "no") " hThread=[" (title.HasKey("hThread") ? title.hThread : "absent") "] ahkReady=[" title.ahkReady() "]")
log("main: after")
ExitApp
