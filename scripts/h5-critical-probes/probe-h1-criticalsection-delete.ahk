#NoTrayIcon
; The second shape of `CriticalSection` on the release of the v1-H: a
; critical section that is not an object is deleted, and the library answers
; the value it was given.
out := A_ScriptDir "\probe-h1-criticalsection-delete.txt"
FileDelete, %out%
FileAppend, % "version=" A_AhkVersion "`n", %out%
cs := CriticalSection()
FileAppend, % "call0=" cs "`n", %out%
answer := CriticalSection(cs)
FileAppend, % "delete=" answer "`n", %out%
FileAppend, % "same=" (answer = cs ? 1 : 0) "`n", %out%
FileAppend, % "end`n", %out%
ExitApp
