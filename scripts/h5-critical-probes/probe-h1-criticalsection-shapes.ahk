#NoTrayIcon
; The shapes of the argument of `CriticalSection` on the release of the v1-H
; that the other probes do not ask: a text, and a call with two arguments.
out := A_ScriptDir "\probe-h1-criticalsection-shapes.txt"
FileDelete, %out%
FileAppend, % "version=" A_AhkVersion "`n", %out%
empty := CriticalSection("")
FileAppend, % "empty=" empty "`n", %out%
text := CriticalSection("abc")
FileAppend, % "text=" text "`n", %out%
two := CriticalSection(1, 2)
FileAppend, % "two=" two "`n", %out%
FileAppend, % "end`n", %out%
ExitApp
