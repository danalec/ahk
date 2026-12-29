#NoTrayIcon
; `CriticalObject` on the release of the v1-H when the first parameter is a
; number that is not the address of an object.
out := A_ScriptDir "\probe-h1-criticalobject-number.txt"
FileDelete, %out%
FileAppend, % "version=" A_AhkVersion "`n", %out%
n := CriticalObject(12345)
FileAppend, % "number_isobject=" IsObject(n) " text=[" n "]`n", %out%
FileAppend, % "end`n", %out%
ExitApp
