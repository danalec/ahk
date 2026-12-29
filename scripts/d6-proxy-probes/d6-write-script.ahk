; The script of the thread of the probe of the write through `A_ParentThread`:
; the thread writes a global of the parent through the proxy, and the parent
; reads what the thread wrote.
out := A_Args.Length ? A_Args[1] : "none"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("thread: A_LineNumber=" A_LineNumber)
log("thread: before the write")
try {
    A_ParentThread.pzz := 9
    log("thread: the write of A_ParentThread.pzz := 9 was made")
} catch as e {
    log("thread: the write of A_ParentThread.pzz failed -> " e.Message)
}
try log("thread: A_ParentThread.pzz after the write -> " A_ParentThread.pzz)
catch as e
    log("thread: the read after the write failed -> " e.Message)
try {
    A_ParentThread.pnew := 3
    log("thread: the write of a global the parent does not have was made")
} catch as e {
    log("thread: the write of A_ParentThread.pnew failed -> " e.Message)
}
try log("thread: A_ParentThread.pnew -> " A_ParentThread.pnew)
catch as e
    log("thread: the read of A_ParentThread.pnew failed -> " e.Message)
SetTimer(KeepAlive, 200)
return

KeepAlive() {
    Sleep(1)
}
