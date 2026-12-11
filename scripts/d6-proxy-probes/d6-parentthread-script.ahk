; The script the thread of the probe of `A_ParentThread` runs. The library
; puts three lines of its own before it, so it must not begin with a
; directive. Every ask is written before it is made, so that a hang leaves
; the line of the ask in the file.
out := A_Args.Length ? A_Args[1] : "none"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("thread: A_LineNumber=" A_LineNumber)
log("thread: A_ThreadID=" A_ThreadID " A_MainThreadID=" A_MainThreadID)
try log("thread: A_ParentThread isobject=" (IsObject(A_ParentThread) ? 1 : 0))
catch as e
    log("thread: A_ParentThread isobject failed -> " e.Message)
log("thread: before the concatenation")
try log("thread: concatenated -> " "x" A_ParentThread)
catch as e
    log("thread: concatenated failed -> " e.Message)
log("thread: before the read of .pzz")
try log("thread: A_ParentThread.pzz -> " A_ParentThread.pzz)
catch as e
    log("thread: A_ParentThread.pzz failed -> " e.Message)
log("thread: before the read of .nosuch")
try log("thread: A_ParentThread.nosuch -> " A_ParentThread.nosuch)
catch as e
    log("thread: A_ParentThread.nosuch failed -> " e.Message)
log("thread: before the call of .Call")
try log("thread: A_ParentThread.Call(pf,1,2) -> " A_ParentThread.Call("pf", "1", "2"))
catch as e
    log("thread: A_ParentThread.Call failed -> " e.Message)
log("thread: before the type")
try log("thread: Type(A_ParentThread)=" Type(A_ParentThread))
catch as e
    log("thread: Type(A_ParentThread) failed -> " e.Message)
log("thread: the end of the asks")
SetTimer(KeepAlive, 200)
return

KeepAlive() {
    Sleep(1)
}
