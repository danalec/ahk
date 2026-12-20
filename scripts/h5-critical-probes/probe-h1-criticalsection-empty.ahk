#NoTrayIcon
; `CriticalSection` on the release of the v1-H when it is given the empty
; text: the probe says how far it went.
out := A_ScriptDir "\probe-h1-criticalsection-empty.txt"
FileDelete, %out%
FileAppend, % "version=" A_AhkVersion "`n", %out%
empty := CriticalSection("")
FileAppend, % "empty=" empty "`n", %out%
FileAppend, % "end`n", %out%
ExitApp
