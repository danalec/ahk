#NoTrayIcon
; `CreateScript` on the release of the v1-H when it is asked for a function
; of the script itself (`Func{}`) and for a span of two labels (`a:b`): the
; library reads the file of the script.
out := A_ScriptDir "\probe-h1-createscript-func.txt"
FileDelete, %out%
FileAppend, % "version=" A_AhkVersion "`n", %out%
s := CreateScript("TheFunc{}")
FileAppend, % "func=[" s "]`n", %out%
t := CreateScript("Start:End")
FileAppend, % "span=[" t "]`n", %out%
ExitApp

TheFunc(a, b)
{
	Return a + b
}

Start:
FileAppend, % "in the span`n", %out%
End:
Return
