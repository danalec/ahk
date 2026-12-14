#NoTrayIcon
; What the release of the v1-H holds as a function of a script among the
; names the probes of the counter and of the turn-taking need.
out := A_ScriptDir "\probe-h1-caps.txt"
FileDelete, %out%
FileAppend, % "version=" A_AhkVersion "`n", %out%
names := ["EnterCriticalSection", "LeaveCriticalSection", "TryEnterCriticalSection", "InitializeCriticalSection", "DeleteCriticalSection", "ObjPtr", "TlsThread", "AhkThread"]
Loop % names.Length()
{
	name := names[A_Index]
	isfunc := IsFunc(name)
	FileAppend, % name ": isfunc=" isfunc "`n", %out%
}
ExitApp
