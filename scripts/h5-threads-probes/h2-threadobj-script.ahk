; The script the thread of `ThreadObj` runs. The library puts three lines
; of its own before it (they share the object of the parent and signal the
; event), so this script must not begin with a directive, and the line
; number of its first statement tells how many lines were put there.
out := A_Args.Length ? A_Args[1] : "none"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)
log("threadobj: A_LineNumber of this statement=" A_LineNumber)
log("threadobj: A_ThreadID=" A_ThreadID)
log("threadobj: A_MainThreadID=" A_MainThreadID)
log("threadobj: A_ParentThread=" (IsSet(A_ParentThread) ? A_ParentThread : "unset"))
log("threadobj: A_ScriptName=[" A_ScriptName "]")
log("threadobj: A_ScriptHwnd=" A_ScriptHwnd)
log("threadobj: A_Args.Length=" A_Args.Length)
SetTimer(KeepAlive, 200)
return

KeepAlive() {
    Sleep(1)
}
