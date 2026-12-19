#Requires AutoHotkey v2.0
A_AllowMainWindow := 1
^!z::Return
Sleep 1500
h := A_ScriptHwnd
cls := Buffer(512, 0)
DllCall("user32\GetClassNameW", "Ptr", h, "Ptr", cls, "Int", 256)
title := Buffer(1024, 0)
DllCall("user32\GetWindowTextW", "Ptr", h, "Ptr", title, "Int", 512)
vis := DllCall("user32\IsWindowVisible", "Ptr", h, "Int")
FileAppend "hwnd=" h " class=" StrGet(cls, "UTF-16") " title=" StrGet(title, "UTF-16") " vis=" vis, "*"
ExitApp
