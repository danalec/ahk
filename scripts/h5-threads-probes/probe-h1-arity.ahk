#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v1-release\Compiler\Lib\AhkThread.ahk
; The arity of `AhkThread` of the v1-H: the page of the help writes five
; parameters (`ScriptOrFile, Params, Title, ScriptIsFile, DllToUse`) and the
; library of the release declares four (`s, p, IsFile, dll`). The probe
; calls it with the five of the page, then with six, and it calls a function
; of the script with one parameter more than it declares, so that what the
; v1 does with a parameter too many is measured apart from the library.
out := A_ScriptDir "\probe-h1-arity.txt"
FileDelete, %out%
log(s) {
    global out
    FileAppend, %s%`n, %out%
}

log("main: before")
log("control: three arguments of a function of one parameter=[" control(1, 2, 3) "]")
five := AhkThread("FileAppend, five`n, " A_ScriptDir "\probe-h1-arity-in.txt", "", "The Title", 0, "")
log("five: isobject=" (IsObject(five) ? "yes" : "no") " hThread=[" (five.HasKey("hThread") ? five.hThread : "absent") "] ready=[" five.ahkReady() "]")
six := AhkThread("FileAppend, six`n, " A_ScriptDir "\probe-h1-arity-in.txt", "", "The Title", 0, "", "one more")
log("six: isobject=" (IsObject(six) ? "yes" : "no") " hThread=[" (six.HasKey("hThread") ? six.hThread : "absent") "] ready=[" six.ahkReady() "]")
title := AhkThread("FileAppend, title`n, " A_ScriptDir "\probe-h1-arity-in.txt", "", "The Title")
log("four with the title: isobject=" (IsObject(title) ? "yes" : "no") " hThread=[" (title.HasKey("hThread") ? title.hThread : "absent") "] ready=[" title.ahkReady() "]")
ExitApp

control(a) {
    return "a=" a
}
