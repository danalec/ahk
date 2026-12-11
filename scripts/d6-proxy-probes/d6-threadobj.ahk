#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v2-release\Compiler\v2\lib\ThreadObj.ahk
; `ThreadObj(script, cmdLine, title)` of the v2-H: what the call answers, and
; what each member of the property syntax answers. Every answer is written as
; it is measured, so that a refusal or a hang leaves the lines before it.
out := A_ScriptDir "\d6-threadobj.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

pzz := 5
pf(a, b) => "parent " a "|" b

log("main: before")
script := FileRead(A_ScriptDir "\d6-thread-script.ahk")
params := '"' A_ScriptDir '\d6-thread-out.txt"'
before := A_TickCount
t := ThreadObj(script, params, "The Title Of D6")
log("main: ThreadObj took " (A_TickCount - before) " ms")
log("main: isobject=" (IsObject(t) ? "yes" : "no"))

; The property syntax: a variable of which script does it read?
try log("main: t.tzz -> " t.tzz)
catch as e
    log("main: t.tzz failed -> " e.Message)
try log("main: t.pzz -> " t.pzz)
catch as e
    log("main: t.pzz failed -> " e.Message)
try log("main: t.nosuch -> " t.nosuch)
catch as e
    log("main: t.nosuch failed -> " e.Message)
try log("main: t.A_AhkVersion -> " t.A_AhkVersion)
catch as e
    log("main: t.A_AhkVersion failed -> " e.Message)
try {
    t.tzz := 9
    log("main: t.tzz := 9 then t.tzz -> " t.tzz)
} catch as e {
    log("main: t.tzz := 9 failed -> " e.Message)
}
try {
    t.pzz := 9
    log("main: t.pzz := 9 then the global of the parent is " pzz)
} catch as e {
    log("main: t.pzz := 9 failed -> " e.Message)
}

; The calls of the members.
try log("main: t.Call(f,1,2) -> " t.Call("f", "1", "2"))
catch as e
    log("main: t.Call(f,1,2) failed -> " e.Message)
try log("main: t.Call(pf,1,2) -> " t.Call("pf", "1", "2"))
catch as e
    log("main: t.Call(pf,1,2) failed -> " e.Message)
try log("main: t.Call(nofunc,1,2) -> " t.Call("nofunc", "1", "2"))
catch as e
    log("main: t.Call(nofunc,1,2) failed -> " e.Message)
try log("main: t.PostCall(f,1,2) -> " t.PostCall("f", "1", "2"))
catch as e
    log("main: t.PostCall(f,1,2) failed -> " e.Message)
try log("main: t.FuncPtr(f) isobject -> " (IsObject(t.FuncPtr("f")) ? 1 : 0))
catch as e
    log("main: t.FuncPtr(f) failed -> " e.Message)
try log("main: t.FuncPtr(nofunc) isobject -> " (IsObject(t.FuncPtr("nofunc")) ? 1 : 0))
catch as e
    log("main: t.FuncPtr(nofunc) failed -> " e.Message)
try log("main: t.LabelPtr(mylabel) isobject -> " (IsObject(t.LabelPtr("mylabel")) ? 1 : 0))
catch as e
    log("main: t.LabelPtr(mylabel) failed -> " e.Message)
try log("main: t.LabelPtr(nolabel) isobject -> " (IsObject(t.LabelPtr("nolabel")) ? 1 : 0))
catch as e
    log("main: t.LabelPtr(nolabel) failed -> " e.Message)
try log("main: t.Exec(global yy := 7) -> " t.Exec("global yy := 7"))
catch as e
    log("main: t.Exec failed -> " e.Message)
try log("main: t.yy after the Exec -> " t.yy)
catch as e
    log("main: t.yy failed -> " e.Message)
try log("main: t.AddScript(global ww := 8, 1) -> " t.AddScript("global ww := 8", 1))
catch as e
    log("main: t.AddScript failed -> " e.Message)
try log("main: t.ww after the AddScript -> " t.ww)
catch as e
    log("main: t.ww failed -> " e.Message)

; The branch of the call whose first parameter is an object.
try log("main: ThreadObj(t) -> " ThreadObj(t))
catch as e
    log("main: ThreadObj(t) failed -> " e.Message)
try log("main: ThreadObj({}) -> " ThreadObj({}))
catch as e
    log("main: ThreadObj({}) failed -> " e.Message)
try log("main: ThreadObj(Map()) -> " ThreadObj(Map()))
catch as e
    log("main: ThreadObj(Map()) failed -> " e.Message)

; A script that begins with a directive does not load in the thread.
before := A_TickCount
t2 := ThreadObj("#Persistent`nFileAppend(`"x`", `"*`")", "", "The Second")
log("main: the second ThreadObj took " (A_TickCount - before) " ms and isobject=" (IsObject(t2) ? "yes" : "no"))

Sleep 900
log("main: the file of the thread:")
try log(FileRead(A_ScriptDir "\d6-thread-out.txt"))
catch as e
    log("main: the file of the thread could not be read: " e.Message)
ExitApp
