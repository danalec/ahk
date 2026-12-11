#Requires AutoHotkey v2.0
; The timers of the thread of the script keep running after the callback
; that took them away ends.
;
; The answer of this probe is the file `probe-notimers.txt` next to it. The
; timer of the callback runs once, so the answer does not depend on the
; pace of the machine.

out := A_ScriptDir "/probe-notimers.txt"

count := 0
SetTimer(Callback, -50)
SetTimer(Tick, 150)
Sleep 500
SetTimer(Tick, 0)
FileAppend("the timer of the script ran: " (count > 0 ? "yes" : "no") "|", out)

Callback() {
    Thread "NoTimers", 1
}

Tick() {
    global count
    count += 1
}
