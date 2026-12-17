#NoTrayIcon
; The three names of this round on the release of the v1-H, asked with
; `IsFunc` and nothing called: a refusal at the load of a call would leave
; no line at all, and this probe says which of the names the release holds
; as a function of a script before any of them is called.
out := A_ScriptDir "\probe-h1-names.txt"
FileDelete, %out%
FileAppend, % "version=" A_AhkVersion "`n", %out%
names := ["CriticalSection", "CriticalObject", "CreateScript", "ObjShare", "AhkThread", "AhkExported", "DynaRun"]
Loop % names.Length()
{
	name := names[A_Index]
	isfunc := IsFunc(name)
	FileAppend, % name ": isfunc=" isfunc "`n", %out%
}
ExitApp
