#NoTrayIcon
; `CreateScript` on the release of the v1-H, called as a function of a
; script: a text that is neither a span of labels nor a function of the
; script itself.
out := A_ScriptDir "\probe-h1-createscript.txt"
FileDelete, %out%
FileAppend, % "version=" A_AhkVersion "`n", %out%
s := CreateScript("x := 1")
FileAppend, % "len=" StrLen(s) " text=[" s "]`n", %out%
t := CreateScript("x := 1`ny := 2")
FileAppend, % "len2=" StrLen(t) " text2=[" t "]`n", %out%
ExitApp
