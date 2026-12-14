#Requires ks
#ErrorStdOut
#Warn All, StdOut

out := ""

; The monitors of the session: the count, and the place of each one.
try {
    count := MonitorGetCount()
    out .= "monitors=" count "`n"
    Loop count {
        MonitorGet A_Index, &left, &top, &width, &height
        out .= "monitor-" A_Index "=" left "," top "," width "," height "`n"
    }
} catch as err {
    out .= "monitors=ERROR: " err.Message "`n"
}

try {
    out .= "primary=" MonitorGetPrimary() "`n"
} catch as err {
    out .= "primary=ERROR: " err.Message "`n"
}

; The hotkeys: the tree grabs the key in the server of X11.
; The runtime asks the desktop which hotkey fired between the statements of
; the script, so the loop gives it the chance to see the key.
;
; WHY the function and not a fat arrow: a fat arrow takes the variables by
; value, and the write of it would not reach the variable of the script.
fired := ""
Hotkey "^!m", onHotkey
onHotkey(*) {
    global fired
    fired := "the-hotkey-fired"
}
Sleep 300
Send "^!m"
Loop 30 {
    Sleep 50
    if fired != ""
        break
}
out .= "hotkey=" (fired = "" ? "SILENT" : fired) "`n"

; And the key state of the server.
out .= "keystate-ctrl=" GetKeyState("Ctrl") "`n"

; The capabilities of the windows, as the names of them.
out .= "capability-windowlist=" WinGetCapability("WindowList") "`n"

FileAppend out, "*"
FileAppend out, "probe-out.txt"
ExitApp
