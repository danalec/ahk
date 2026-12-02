; The hotkey of the numpad moves the pointer, and the script asks the
; machine where the pointer is.
;
; The recipe is the combination of the AHK_X11: a hotkey, the mouse, and
; the wait of the machine -- the dispatcher of the hotkeys runs while the
; script waits, and the pointer is where the hotkey put it.

^Numpad0::MouseMove(120, 240)

Sleep(30)

MouseGetPos(&x, &y)
FileAppend(x "," y, "*")
