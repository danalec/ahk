#Requires AutoHotkey v2.0
; The v2 twin of persist-events.ahk: the hotkey keeps the script alive and the
; timer proves the staying-alive loop serves events, then ends the script.
SetTimer the_timer, 300
^!z::Return
the_timer() {
    FileAppend "tick", "*"
    ExitApp
}
