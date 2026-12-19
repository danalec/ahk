#NoTrayIcon
; `CreateScript` asked of the tree under the h2: the line before the call
; says whether the refusal came at the load or at the call.
out := A_ScriptDir "\tree-h2-createscript.txt"
if FileExist(out)
    FileDelete(out)
log(s) => FileAppend(s "`n", out)

log("before the call")
s := CreateScript("x := 1")
log("len -> " StrLen(s) " text=[" s "]")
log("end")
ExitApp
