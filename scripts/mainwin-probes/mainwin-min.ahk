#Requires AutoHotkey v2.0
A_AllowMainWindow := 1
Sleep 2000
h := A_ScriptHwnd
vis := DllCall("user32\IsWindowVisible", "Ptr", h, "Int")
FileAppend "vis=" vis, "*"
ExitApp
