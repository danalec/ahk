#NoTrayIcon
; `ObjShare` on the release of the v1-H: the shape of the two answers. The
; name is called directly, without the library included by hand.
out := A_ScriptDir "\d6-h1-objshare.txt"
FileDelete, %out%
FileAppend, before`n, %out%
thing := {zz: 5}
n := ObjShare(thing)
FileAppend, % "ObjShare(object) isobject=" (IsObject(n) ? 1 : 0) "`n", %out%
o := ObjShare(n)
FileAppend, % "ObjShare(number) isobject=" (IsObject(o) ? 1 : 0) "`n", %out%
FileAppend, % "o.zz=" o.zz "`n", %out%
FileAppend, % "o.nosuch=" o.nosuch "`n", %out%
ExitApp
