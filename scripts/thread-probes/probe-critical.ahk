#Requires AutoHotkey v2.0
; The criticality of the thread of a timer callback does not outlive it.
;
; The answer of this probe is the file `probe-critical.txt` next to it: the
; criticality of the script after the callback that made itself critical.
; The timer of the callback runs once (the period is negative), so the
; answer does not depend on the pace of the machine.

out := A_ScriptDir "/probe-critical.txt"

SetTimer(Callback, -50)
Sleep 300
FileAppend("the criticality of the script: " A_IsCritical "|", out)

Callback() {
    global out
    Critical(true)
    FileAppend("the criticality of the callback: " A_IsCritical "|", out)
}
