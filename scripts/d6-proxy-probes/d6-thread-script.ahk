; The script the thread of `ThreadObj` runs. The library puts three lines of
; its own before it, so it must not begin with a directive, and the line
; number of its first statement tells how many lines were put there.
out := A_Args.Length ? A_Args[1] : "none"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("thread: A_LineNumber=" A_LineNumber)
log("thread: A_ThreadID=" A_ThreadID " A_MainThreadID=" A_MainThreadID)
log("thread: A_ScriptName=[" A_ScriptName "] A_Args.Length=" A_Args.Length)

tzz := 5
yy := 0
ww := 0
ran := 0
f(a, b) => "thread " a "|" b

; The names the property syntax of `ThreadObj` calls: are they functions of
; the script of the thread, the way they are of the script that made it?
try log("thread: FindFunc(f) isobject=" (IsObject(FindFunc("f")) ? 1 : 0))
catch as e
    log("thread: FindFunc(f) failed -> " e.Message)
try log("thread: FindFunc(nofunc) isobject=" (IsObject(FindFunc("nofunc")) ? 1 : 0))
catch as e
    log("thread: FindFunc(nofunc) failed -> " e.Message)
try log("thread: FindLabel(mylabel) isobject=" (IsObject(FindLabel("mylabel")) ? 1 : 0))
catch as e
    log("thread: FindLabel(mylabel) failed -> " e.Message)
try log("thread: FindLabel(nolabel) isobject=" (IsObject(FindLabel("nolabel")) ? 1 : 0))
catch as e
    log("thread: FindLabel(nolabel) failed -> " e.Message)
try log("thread: ahkExec(global exec_ran := 1) -> " ahkExec("global exec_ran := 1"))
catch as e
    log("thread: ahkExec failed -> " e.Message)
try log("thread: addScript(global added := 1, 1) -> " addScript("global added := 1", 1))
catch as e
    log("thread: addScript failed -> " e.Message)

; What the thread sees of the parent that made it.
try log("thread: A_ParentThread isobject=" (IsObject(A_ParentThread) ? 1 : 0))
catch as e
    log("thread: A_ParentThread isobject failed -> " e.Message)
try log("thread: A_ParentThread concatenated -> " "x" A_ParentThread)
catch as e
    log("thread: A_ParentThread concatenated failed -> " e.Message)
try log("thread: Type(A_ParentThread)=" Type(A_ParentThread))
catch as e
    log("thread: Type(A_ParentThread) failed -> " e.Message)
try log("thread: A_ParentThread.tzz -> " A_ParentThread.tzz)
catch as e
    log("thread: A_ParentThread.tzz failed -> " e.Message)
try log("thread: A_ParentThread.pzz -> " A_ParentThread.pzz)
catch as e
    log("thread: A_ParentThread.pzz failed -> " e.Message)
try log("thread: A_ParentThread.Call(pf,1,2) -> " A_ParentThread.Call("pf", "1", "2"))
catch as e
    log("thread: A_ParentThread.Call failed -> " e.Message)

SetTimer(KeepAlive, 200)
mylabel:
ran += 1
log("thread: the label ran " ran)
return

KeepAlive() {
    Sleep(1)
}
