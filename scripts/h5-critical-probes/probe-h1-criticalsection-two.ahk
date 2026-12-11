#NoTrayIcon
; `CriticalSection` on the release of the v1-H with two arguments: the line
; before the call says whether the refusal came at the load or at the call.
out := A_ScriptDir "\probe-h1-criticalsection-two.txt"
FileDelete, %out%
FileAppend, % "version=" A_AhkVersion "`n", %out%
two := CriticalSection(1, 2)
FileAppend, % "two=" two "`n", %out%
FileAppend, % "end`n", %out%
ExitApp
