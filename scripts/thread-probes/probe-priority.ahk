#Requires AutoHotkey v2.0
; The priority of the thread of a timer callback: the timer that it
; creates does not run while the callback runs, and it runs after it.
;
; The thread of the script is at priority ten, and the timer that starts
; the callback is at priority fifteen: the callback runs (fifteen is at
; least ten), and the thread of the callback is at priority fifteen. The
; timer that the callback creates is at priority twelve: it is less than
; the priority of the thread that would interrupt it while the callback
; runs, and it is more than the priority of the script.
;
; The answer of this probe is the file `probe-priority.txt` next to it. The
; timer of the callback runs once, so the answer does not depend on the
; pace of the machine.

out := A_ScriptDir "/probe-priority.txt"

count := 0
inside := 0
Thread "Priority", 10

SetTimer(Callback, -50, 15)
Sleep 400
FileAppend("the timer of the callback ran while it ran: " (inside > 0 ? "yes" : "no") "|", out)
FileAppend("the timer of the callback ran after it: " (count > 0 ? "yes" : "no") "|", out)

Callback() {
    global count, inside
    SetTimer(Nested, 20, 12)
    Sleep 150
    inside := count
}

Nested() {
    global count
    count += 1
}
