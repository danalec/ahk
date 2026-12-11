#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v2-release\Compiler\v2\lib\ThreadObj.ahk
; The numbers `FuncPtr` and `LabelPtr` of the object of `ThreadObj` answer, and
; the answers of a call with one argument (the two other parameters default).
out := A_ScriptDir "\d6-ptrs.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("main: before")
script := FileRead(A_ScriptDir "\d6-thread-script.ahk")
t := ThreadObj(script, '"' A_ScriptDir '\d6-ptrs-in.txt"', "The Title Of The Pointers")
log("main: isobject=" (IsObject(t) ? "yes" : "no"))
try log("main: t.FuncPtr(f) -> " t.FuncPtr("f") " isobject=" (IsObject(t.FuncPtr("f")) ? 1 : 0))
catch as e
    log("main: t.FuncPtr(f) failed -> " e.Message)
try log("main: t.FuncPtr(nofunc) -> " t.FuncPtr("nofunc"))
catch as e
    log("main: t.FuncPtr(nofunc) failed -> " e.Message)
try log("main: t.LabelPtr(mylabel) -> " t.LabelPtr("mylabel"))
catch as e
    log("main: t.LabelPtr(mylabel) failed -> " e.Message)
try log("main: t.LabelPtr(nolabel) -> " t.LabelPtr("nolabel"))
catch as e
    log("main: t.LabelPtr(nolabel) failed -> " e.Message)
try log("main: t.FuncPtr(f)() -> " t.FuncPtr("f").Call("1", "2"))
catch as e
    log("main: the call of the pointer failed -> " e.Message)
; One argument: the command line and the title default.
before := A_TickCount
t2 := ThreadObj('FileAppend("x", "*")')
log("main: the call of one argument took " (A_TickCount - before) " ms and isobject=" (IsObject(t2) ? "yes" : "no"))
Sleep 400
ExitApp
