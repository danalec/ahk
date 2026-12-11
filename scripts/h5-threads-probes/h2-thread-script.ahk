#NoTrayIcon
; The script a thread of the v2-H runs: the text `NewThread` is given.
; It writes what it sees to the file of its first argument and stays
; alive through a timer, so that the thread the script made can be asked
; things.
;
; `#Persistent` is NOT a directive of the v2-H (measured: the thread of a
; script that carries it answers "This line does not contain a recognized
; action"), so the thread is kept alive by a timer instead. The callback
; of the timer has a body: an empty one threw an access violation in the
; thread (measured).
out := A_Args.Length ? A_Args[1] : A_ScriptDir "\probe-h2-thread-in.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)
log("thread: A_LineNumber of this statement=" A_LineNumber)
log("thread: version=" A_AhkVersion)
log("thread: A_ThreadID=" A_ThreadID)
log("thread: A_MainThreadID=" A_MainThreadID)
log("thread: A_ParentThread=" (IsSet(A_ParentThread) ? A_ParentThread : "unset"))
log("thread: A_ScriptName=[" A_ScriptName "]")
log("thread: A_ScriptFullPath=[" A_ScriptFullPath "]")
log("thread: A_ScriptDir=[" A_ScriptDir "]")
log("thread: A_ScriptHwnd=" A_ScriptHwnd)
log("thread: A_Args.Length=" A_Args.Length)
for index, word in A_Args
    log("thread: arg" index "=[" word "]")
zz := 5
f(a, b) => a "|" b
SetTimer(KeepAlive, 200)
log("thread: the timer is set")
return

KeepAlive() {
    Sleep(1)
}

mylabel:
log("thread: the label ran")
return
