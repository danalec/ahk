#Requires AutoHotkey v2.0
; The timer that a callback creates outlives the callback: it belongs to
; the session, and it runs when the thread of the script is the one that
; it may interrupt.
;
; The answer of this probe is the file `probe-nested.txt` next to it. The
; timer of the callback runs once, so the answer does not depend on the
; pace of the machine.

out := A_ScriptDir "/probe-nested.txt"

count := 0
SetTimer(Callback, -50)
Sleep 500
FileAppend("the timer of the callback outlived it: " (count > 0 ? "yes" : "no") "|", out)

Callback() {
    SetTimer(Nested, 100, 12)
}

Nested() {
    global count
    count += 1
}
