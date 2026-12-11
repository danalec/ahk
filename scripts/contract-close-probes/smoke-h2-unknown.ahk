#NoTrayIcon
; The smoke of the probes of the v2-H: a name that is no function of a
; script. The line before the call says whether the refusal came at the
; load or at the call.
out := A_ScriptDir "\smoke-h2-unknown.txt"
if FileExist(out)
    FileDelete(out)
FileAppend("before the call`n", out)
x := NoSuchFunctionHere()
FileAppend("after the call`n", out)
ExitApp()
