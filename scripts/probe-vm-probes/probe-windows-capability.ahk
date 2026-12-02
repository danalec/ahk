#Requires ks
#ErrorStdOut
#Warn All, StdOut

out := ""

; The capability of the windows of this desktop, as the tree answers it.
out .= "WindowList=" WinGetCapability("WindowList") "`n"
out .= "AlwaysOnTopGet=" WinGetCapability("AlwaysOnTopGet") "`n"
out .= "AlwaysOnTopSet=" WinGetCapability("AlwaysOnTopSet") "`n"
out .= "WindowEnabledGet=" WinGetCapability("WindowEnabledGet") "`n"
out .= "ControlEnabledGet=" WinGetCapability("ControlEnabledGet") "`n"
out .= "WindowActivate=" WinGetCapability("WindowActivate") "`n"
out .= "WindowMinimize=" WinGetCapability("WindowMinimize") "`n"
out .= "WindowClose=" WinGetCapability("WindowClose") "`n"

; A window of another program: can the tree close it?
try {
    Run("notepad.exe")
    WinWait("Notepad", , 10)
    WinClose("Notepad")
    Sleep(500)
    out .= "winclose-of-a-foreign-window=OK`n"
} catch as err {
    out .= "winclose-of-a-foreign-window=ERROR: " err.Message "`n"
}

FileAppend out, "probe-out.txt"
ExitApp
