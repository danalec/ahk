#NoTrayIcon
; The second parameter of `CriticalObject` on the release of the v1-H: the
; reference of the object (`1`) and the reference of the critical section
; (`2`).
out := A_ScriptDir "\probe-h1-criticalobject-unwrap.txt"
FileDelete, %out%
FileAppend, % "version=" A_AhkVersion "`n", %out%
o := {count: 0}
c := CriticalObject(o)
FileAppend, % "isobject=" IsObject(c) "`n", %out%
p := CriticalObject(c, 1)
FileAppend, % "objref=" p "`n", %out%
q := CriticalObject(c, 2)
FileAppend, % "crisec=" q "`n", %out%
r := CriticalObject(c, 3)
FileAppend, % "mode3_isobject=" IsObject(r) "`n", %out%
ExitApp
