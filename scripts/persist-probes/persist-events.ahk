#Requires AutoHotkey v1.1
; The hotkey keeps the script alive after the auto-execute section; the timer
; proves the staying-alive loop still serves events. The timer fires once,
; writes a marker and ends the script. A faithful runner prints "tick" and
; exits cleanly on its own (no kill needed).
SetTimer, the_timer, 300
^!z::Return
the_timer:
FileAppend, tick, *
ExitApp
