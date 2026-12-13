#Requires AutoHotkey v2.0
; The script before this one held a key down and ended without letting it
; go.
;
; The answer of this probe is the file `probe-key-check.txt` next to it.
;
; The answer that is expected is 0: the key that the script held down is
; released when the script ends, the same way that the official does it.

out := A_ScriptDir "/probe-key-check.txt"

FileAppend("after=" GetKeyState("F1") "|", out)
