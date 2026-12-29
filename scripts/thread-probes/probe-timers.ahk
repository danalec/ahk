#Requires AutoHotkey v2.0
; The timers of the thread of the script run while the callback that
; interrupted it runs.
;
; The answer of this probe is the file `probe-timers.txt` next to it. The
; timer of the callback runs once, so the answer does not depend on the
; pace of the machine.

out := A_ScriptDir "/probe-timers.txt"

count := 0
SetTimer(Tick, 50)
SetTimer(Callback, -100)
Sleep 600
SetTimer(Tick, 0)
FileAppend("the timer of the script ran while the callback ran: " (count > 0 ? "yes" : "no") "|", out)

Tick() {
    global count
    count += 1
}

Callback() {
    Sleep 300
}
