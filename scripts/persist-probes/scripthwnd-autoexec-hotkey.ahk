#Requires AutoHotkey v1.1
; Closes the "A_ScriptHwnd cannot be used with a hotkey active" claim: here the
; read is INSIDE the auto-execute section (before the hotkey label) and the
; ExitApp is reachable, so the script prints MARK + the handle and ends. If the
; binary refused the read at load time, MARK would be absent.
FileAppend, MARK, *
h := A_ScriptHwnd
FileAppend, hwnd=%h%, *
ExitApp
^!z::Return
