#Requires AutoHotkey v2.0
; The depth of the calls is the depth of the thread: a callback that
; recurses deep does not spend the depth of the script.
;
; The answer of this probe is the file `probe-depth.txt` next to it.
; The recursion is nine hundred deep, and the limit of the official of the
; v2.0.33 is around eleven hundred (measured): the two recursions of the
; script and of the callback are more than the limit of the whole run, and
; not more than the limit of a thread.

out := A_ScriptDir "/probe-depth.txt"

SetTimer(Callback, -50)
Sleep(100)
Deep(900)
FileAppend("the script recursed|", out)

Callback() {
    global out
    Deep(900)
    FileAppend("the callback recursed|", out)
}

Deep(n) {
    if (n > 0)
        Deep(n - 1)
}
