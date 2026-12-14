#NoTrayIcon
; `CriticalSection` on the release of the v1-H when it is given a text that
; is not a number: the probe says how far it went.
out := A_ScriptDir "\probe-h1-criticalsection-text.txt"
FileDelete, %out%
FileAppend, % "version=" A_AhkVersion "`n", %out%
text := CriticalSection("abc")
FileAppend, % "text=" text "`n", %out%
FileAppend, % "end`n", %out%
ExitApp
