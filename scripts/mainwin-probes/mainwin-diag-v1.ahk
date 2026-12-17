#Requires AutoHotkey v1.1
#NoEnv
Sleep 1500
h := A_ScriptHwnd
iw := DllCall("IsWindow", "Ptr", h, "Int")
vis := DllCall("IsWindowVisible", "Ptr", h, "Int")
WinGetTitle, title, ahk_id %h%
FileAppend, hwnd=%h% IsWindow=%iw% vis=%vis% title=%title%, *
ExitApp
