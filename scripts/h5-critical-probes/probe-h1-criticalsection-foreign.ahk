#NoTrayIcon
; `CriticalSection` on the release of the v1-H when it is given a number that
; is not one of its critical sections: the probe says how far it went.
out := A_ScriptDir "\probe-h1-criticalsection-foreign.txt"
FileDelete, %out%
FileAppend, % "version=" A_AhkVersion "`n", %out%
answer := CriticalSection(12345)
FileAppend, % "foreign=" answer "`n", %out%
FileAppend, % "end`n", %out%
ExitApp
