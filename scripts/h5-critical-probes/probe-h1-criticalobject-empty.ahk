#NoTrayIcon
; `CriticalObject` on the release of the v1-H when it is given nothing, and
; when it is given a value that is not an object.
out := A_ScriptDir "\probe-h1-criticalobject-empty.txt"
FileDelete, %out%
FileAppend, % "version=" A_AhkVersion "`n", %out%
e := CriticalObject()
FileAppend, % "noarg_isobject=" IsObject(e) " text=[" e "]`n", %out%
s := CriticalObject("x")
FileAppend, % "text_isobject=" IsObject(s) " text=[" s "]`n", %out%
ExitApp
