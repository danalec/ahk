#NoTrayIcon
; `NewThread` is a name of the h2 alone (the contract of the fork): this
; probe calls it directly on the release of the v1-H. A refusal at the load
; leaves the line before the call in the file, and the box of the refusal
; on the desktop of the probe.
out := A_ScriptDir "\probe-h1-name-newthread.txt"
FileDelete, %out%
FileAppend, before the call`n, %out%
t := NewThread("")
FileAppend, after the call`n, %out%
ExitApp
