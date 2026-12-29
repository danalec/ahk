#Requires AutoHotkey v2.0
A_AllowMainWindow := 1
SetTimer CheckVis, 1500
CheckVis() {
    h := A_ScriptHwnd
    vis := DllCall("user32\IsWindowVisible", "Ptr", h, "Int")
    FileAppend "vis=" vis, "*"
    ExitApp
}
