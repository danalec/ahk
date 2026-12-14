#NoTrayIcon
; `CriticalSection` on the release of the v1-H, called as a function of a
; script without any library included by hand. Every answer is written as it
; is measured, so that a refusal at the load leaves the lines before it.
out := A_ScriptDir "\probe-h1-criticalsection.txt"
FileDelete, %out%
FileAppend, % "version=" A_AhkVersion "`n", %out%
cs := CriticalSection()
FileAppend, % "call0=" cs "`n", %out%
cs2 := CriticalSection()
FileAppend, % "call1=" cs2 "`n", %out%
FileAppend, % "same=" (cs = cs2 ? 1 : 0) "`n", %out%
FileAppend, % "isobject=" IsObject(cs) "`n", %out%
ExitApp
