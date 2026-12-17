; The text of the window that has the focus, and the place of the pointer,
; and a tip that says where the pointer is.
;
; The recipe is the combination of the AHK_X11: the text of a window, the
; place of the pointer, and the tip.

MouseGetPos(&x, &y)

text := WinGetText()
ToolTip("the pointer is at " x "," y)

FileAppend(x "," y " " text, "*")
