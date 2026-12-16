#Requires AutoHotkey v1.1
#NoEnv
; Measured: with a hotkey, the eager main window is not caught by EnumWindows
; by PID (0 top-level windows even after 2500ms), and a script that reads the
; A_ScriptHwnd with the hotkey active blocks in the_window_of_the_script wait
; (the report stops at the HotkeyDefinition). The v1 with-hotkey main window is
; an architectural difference of the hook/thread path, recorded as remaining.
^!z::Return
Sleep 3000
