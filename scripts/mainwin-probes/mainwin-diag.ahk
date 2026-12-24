#Requires AutoHotkey v2.0
A_AllowMainWindow := 1
Sleep 2000
h := A_ScriptHwnd
iw := DllCall("user32\IsWindow", "Ptr", h, "Int")
vis := DllCall("user32\IsWindowVisible", "Ptr", h, "Int")
FileAppend "hwnd=" h " IsWindow=" iw " vis=" vis, "*"
ExitApp
