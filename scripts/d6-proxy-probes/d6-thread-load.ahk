; The script of the thread of the probe of `ThreadObj`, run on its own by the
; release of the v2-H: it tells whether the script of the thread loads, and
; why it does not.
out := A_ScriptDir "\d6-thread-load.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("load: A_LineNumber=" A_LineNumber)
log("load: A_ThreadID=" A_ThreadID " A_MainThreadID=" A_MainThreadID)
log("load: A_ScriptName=[" A_ScriptName "]")
for name in ["ObjShare", "ThreadObj", "getvar", "FindFunc", "FindLabel", "ahkExec", "addScript", "ahkLabel", "A_ParentThread"] {
    try {
        value := %name%
        log("load: " name " read -> type=" Type(value))
    } catch as e {
        log("load: " name " read failed -> " e.Message)
    }
}
tzz := 5
yy := 0
ww := 0
ran := 0
f(a, b) => "thread " a "|" b
SetTimer(KeepAlive, 200)
mylabel:
ran += 1
log("load: the label ran " ran)
return

KeepAlive() {
    Sleep(1)
}
