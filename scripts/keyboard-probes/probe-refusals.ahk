#Requires AutoHotkey v2.0
; The answers that the backend of the box gives to the questions that the
; machine of the session cannot answer.
;
; The signature of the two commands is the one of the official of the
; v2.0.33: measured on it, `MonitorGetWorkArea` takes the number of the
; monitor and the four references, and `WinSetAlwaysOnTop` takes a number
; where a title is refused.

out := "/home/danalec/ahk-build/probe-refusals.out.txt"

try {
    FileAppend("style=" WinGetStyle("the probe window") "|", out)
} catch as e {
    FileAppend("style refused: " e.Message "|", out)
}

try {
    MonitorGetWorkArea 1, &left, &top, &right, &bottom
    FileAppend("workarea=" left "," top "," right "," bottom "|", out)
} catch as e {
    FileAppend("workarea refused: " e.Message "|", out)
}
