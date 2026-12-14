#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v2-release\Compiler\v2\lib\NewThread.ahk
; The variables of a thread of the v2-H: what `ahkgetvar` answers for a global
; of the thread, for a built-in variable and for a name that is not the name
; of a variable. `ahkassign` is not asked here: it hangs the caller on a live
; thread of the v2-H (measured in `probe-h2-newthread`).
;
; The first parameter of the probe says which reads it asks: the reads that
; hang the caller are asked one at a time, so that the answers before them
; are in the file when the launcher kills the probe at the timeout.
out := A_ScriptDir "\probe-h2-thread-vars.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

which := A_Args.Length ? A_Args[1] : "builtins"
script := FileRead(A_ScriptDir "\h2-thread-script.ahk")
t := NewThread(script, '"' A_ScriptDir '\probe-h2-thread-vars-in.txt"', "The Title", 0)
Sleep 600
log("main: which=" which)
if (which = "builtins") {
    log("main: ahkgetvar zz=[" t.ahkgetvar("zz", 0) "]")
    log("main: ahkgetvar A_AhkVersion=[" t.ahkgetvar("A_AhkVersion", 0) "]")
    log("main: ahkgetvar A_ThreadID=[" t.ahkgetvar("A_ThreadID", 0) "]")
    log("main: ahkgetvar A_MainThreadID=[" t.ahkgetvar("A_MainThreadID", 0) "]")
    log("main: ahkgetvar A_ScriptName=[" t.ahkgetvar("A_ScriptName", 0) "]")
    log("main: ahkgetvar A_ScriptHwnd=[" t.ahkgetvar("A_ScriptHwnd", 0) "]")
} else if (which = "novar") {
    log("main: ahkgetvar novar=[" t.ahkgetvar("novar", 0) "]")
} else if (which = "notaname") {
    log("main: ahkgetvar 1abc=[" t.ahkgetvar("1abc", 0) "]")
}
log("main: ahkterminate=" t.ahkterminate())
ExitApp
