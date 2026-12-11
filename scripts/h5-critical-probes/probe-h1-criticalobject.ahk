#NoTrayIcon
; `CriticalObject` on the release of the v1-H, called as a function of a
; script: the object it answers, the read and the write of a member of it,
; and what the object it was made of answers.
out := A_ScriptDir "\probe-h1-criticalobject.txt"
FileDelete, %out%
FileAppend, % "version=" A_AhkVersion "`n", %out%
o := {count: 0}
c := CriticalObject(o)
FileAppend, % "isobject=" IsObject(c) "`n", %out%
FileAppend, % "same_object=" (c = o ? 1 : 0) "`n", %out%
c.count := c.count + 1
FileAppend, % "read=" c.count "`n", %out%
FileAppend, % "orig=" o.count "`n", %out%
ExitApp
