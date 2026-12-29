#NoTrayIcon
; `CriticalSection` asked of the tree under the h1: the line before the call
; says whether the refusal came at the load or at the call.
out := A_ScriptDir "\tree-h1-criticalsection.txt"
FileDelete, %out%
FileAppend, % "before the call`n", %out%
cs := CriticalSection()
FileAppend, % "call0=" cs "`n", %out%
FileAppend, % "end`n", %out%
ExitApp
