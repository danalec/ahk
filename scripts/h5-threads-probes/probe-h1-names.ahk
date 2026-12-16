#NoTrayIcon
; The three names of the phase H5 called directly, without the library:
; `AhkThread` is not a function of a script of the v1-H. The probe writes
; one line before the call, so that the report tells whether the refusal
; came at the load or at the call.
out := A_ScriptDir "\probe-h1-names.txt"
FileDelete, %out%
FileAppend, before the call`n, %out%
t := AhkThread("")
FileAppend, after the call`n, %out%
ExitApp
