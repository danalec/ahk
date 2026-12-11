#NoTrayIcon
#Include C:\Users\danalec\Documents\src\ahk-project\ahkdll-v1-release\Compiler\Lib\AhkThread.ahk
; The variables of a thread of the v1-H: what `ahkgetvar` answers for a global
; of the thread, for a built-in variable and for a name that is not the name
; of a variable, and what `ahkassign` answers for each of them.
out := A_ScriptDir "\probe-h1-thread-vars.txt"
FileDelete, %out%
log(s) {
    global out
    FileAppend, %s%`n, %out%
}

FileRead, script, %A_ScriptDir%\h1-thread-script.ahk
t := AhkThread(script, A_ScriptDir "\probe-h1-thread-vars-in.txt", 0)
Sleep 700
log("main: ahkgetvar zz=[" t.ahkgetvar("zz", 0, 0) "]")
log("main: ahkgetvar novar=[" t.ahkgetvar("novar", 0, 0) "]")
log("main: ahkgetvar 1abc=[" t.ahkgetvar("1abc", 0, 0) "]")
log("main: ahkgetvar A_AhkVersion=[" t.ahkgetvar("A_AhkVersion", 0, 0) "]")
log("main: ahkgetvar A_ScriptName=[" t.ahkgetvar("A_ScriptName", 0, 0) "]")
log("main: ahkgetvar A_AhkVersion pointer=[" t.ahkgetvar("A_AhkVersion", 1, 0) "]")
log("main: ahkassign zz 7=[" t.ahkassign("zz", "7") "]")
log("main: ahkgetvar zz after the assign=[" t.ahkgetvar("zz", 0, 0) "]")
log("main: ahkassign 1abc=[" t.ahkassign("1abc", "x") "]")
log("main: ahkgetvar 1abc after the assign=[" t.ahkgetvar("1abc", 0, 0) "]")
log("main: ahkassign A_AhkVersion=[" t.ahkassign("A_AhkVersion", "x") "]")
log("main: ahkgetvar A_AhkVersion after the assign=[" t.ahkgetvar("A_AhkVersion", 0, 0) "]")
t.ahkTerminate(0)
ExitApp
