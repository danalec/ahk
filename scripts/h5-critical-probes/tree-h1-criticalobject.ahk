#NoTrayIcon
; `CriticalObject` asked of the tree under the h1: the line before the call
; says whether the refusal came at the load or at the call.
out := A_ScriptDir "\tree-h1-criticalobject.txt"
FileDelete, %out%
FileAppend, % "before the call`n", %out%
o := {count: 0}
c := CriticalObject(o)
FileAppend, % "isobject=" IsObject(c) "`n", %out%
FileAppend, % "end`n", %out%
ExitApp
