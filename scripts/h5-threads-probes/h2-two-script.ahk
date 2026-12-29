; The script the two threads of `probe-h2-two` run: it writes what it sees
; to the file of its first argument, stays alive through a timer, and has
; the function that sets a global, so that the two threads can be asked
; whether a global of one is seen by the other. No directive at the top:
; the library of `NewThread` puts a line before the script when the
; `Wait` is not 0.
out := A_Args.Length ? A_Args[1] : "none"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)
log("thread: A_ThreadID=" A_ThreadID " A_MainThreadID=" A_MainThreadID)
log("thread: A_ScriptHwnd=" A_ScriptHwnd " A_ScriptName=[" A_ScriptName "]")
zz := 5
setglobal(v) {
    global shared
    shared := v
    return "ok"
}
SetTimer(KeepAlive, 200)
return

KeepAlive() {
    Sleep(1)
}
