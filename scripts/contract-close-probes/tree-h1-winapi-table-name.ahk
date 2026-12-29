#NoTrayIcon
; A name of the table of the page `WinApi` called directly, the way the page documents it (`OutputVar := Function(Arg1, Arg2, ...)`).
out := A_ScriptDir "\tree-h1-winapi-table-name.txt"
FileDelete, %out%
FileAppend, loaded`n, %out%
x := IsWindowVisible(0)
FileAppend, IsWindowVisible(0) -> %x%`n, %out%
ExitApp
