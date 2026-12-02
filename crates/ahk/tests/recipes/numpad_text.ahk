; The hotkey writes a text, and the script waits for the key that the
; hotkey is bound to.
;
; The recipe is the combination of the AHK_X11: a hotkey, the keyboard, and
; the wait of a key.

#Numpad0::Send "numpad"

Sleep(30)

KeyWait("Numpad0")
FileAppend("the key is up", "*")
