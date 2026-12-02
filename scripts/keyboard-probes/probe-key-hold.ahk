#Requires AutoHotkey v2.0
; The script holds a key down and ends without letting it go.
;
; The answer of this probe is the file `probe-key-hold.txt` next to it.
;
; The key must not stay down when the script ends: measured on the binary
; of the v2.0.33, the script that sends `{F13 down}` and ends leaves the
; key up -- the next script asks `GetKeyState("F13")` and the answer is 0.

out := A_ScriptDir "/probe-key-hold.txt"

Send "{F1 down}"
Sleep 300
FileAppend("held=" GetKeyState("F1") "|", out)
