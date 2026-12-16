#Requires AutoHotkey v1.1
; A hotkey makes the script persistent: the auto-execute section ends at the
; hotkey label and the script keeps running, waiting for the key. There is no
; reachable ExitApp, so a faithful runner stays alive until it is stopped.
^!z::Return
