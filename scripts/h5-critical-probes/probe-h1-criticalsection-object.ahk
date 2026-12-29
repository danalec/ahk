#NoTrayIcon
; `CriticalSection` on the release of the v1-H when it is given an object:
; the library deletes the critical sections it made and answers zero.
out := A_ScriptDir "\probe-h1-criticalsection-object.txt"
FileDelete, %out%
FileAppend, % "version=" A_AhkVersion "`n", %out%
cs := CriticalSection()
FileAppend, % "call0=" cs "`n", %out%
answer := CriticalSection({})
FileAppend, % "object=" answer "`n", %out%
FileAppend, % "end`n", %out%
ExitApp
