#NoTrayIcon
; `CriticalObject` on the release of the v1-H when the first parameter is a
; text: the probe says how far it went before the call.
out := A_ScriptDir "\probe-h1-criticalobject-text.txt"
FileDelete, %out%
FileAppend, % "version=" A_AhkVersion "`n", %out%
s := CriticalObject("x")
FileAppend, % "text_isobject=" IsObject(s) " text=[" s "]`n", %out%
FileAppend, % "end`n", %out%
ExitApp
