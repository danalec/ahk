#Requires AutoHotkey v2.0
; The state of a key while the script holds it down and after it lets it
; go. F1 is used because it types nothing.
;
; The answer of this probe is the file `probe-key-state.txt` next to it.
;
; The state that is expected is the one of the official: measured on the
; binary of the v2.0.33, `GetKeyState("F13")` answers 1 while the script
; holds the key and 0 after it lets it go.

out := A_ScriptDir "/probe-key-state.txt"

FileAppend("before=" GetKeyState("F1") "|", out)
Send "{F1 down}"
Sleep 400
FileAppend("held=" GetKeyState("F1") "|", out)
Send "{F1 up}"
Sleep 400
FileAppend("after=" GetKeyState("F1") "|", out)
