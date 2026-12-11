#Requires ks
#ErrorStdOut
#Warn All, StdOut

out := ""
pid := Run("notepad.exe")
Sleep(2500)

; The state of a window of another program: it is minimized and restored.
try {
    WinWait("Notepad", , 5)
    WinMinimize("Notepad")
    Sleep(600)
    out .= "winminimize=OK`n"
    out .= "minimized=" (WinGetStyle("Notepad") & 0x20000000 ? 1 : 0) "`n"
    WinRestore("Notepad")
    Sleep(600)
    out .= "winrestore=OK`n"
} catch as err {
    out .= "winstate=ERROR: " err.Message "`n"
}

; And it is closed.
try {
    WinClose("Notepad")
    Sleep(1200)
    out .= "winclose=OK`n"
} catch as err {
    out .= "winclose=ERROR: " err.Message "`n"
}
out .= "notepad-still-there=" WinExist("Notepad") "`n"

try ProcessClose(pid)
FileAppend out, "probe-out.txt"
ExitApp
