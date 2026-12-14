#NoTrayIcon
; `CreateScript` asked of the tree under the h1: the line before the call
; says whether the refusal came at the load or at the call.
out := A_ScriptDir "\tree-h1-createscript.txt"
FileDelete, %out%
FileAppend, % "before the call`n", %out%
s := CreateScript("x := 1")
FileAppend, % "len=" StrLen(s) " text=[" s "]`n", %out%
FileAppend, % "end`n", %out%
ExitApp
