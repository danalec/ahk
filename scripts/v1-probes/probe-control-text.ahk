; the window text of the controls whose Text is content, not a caption
;
; Measured on the binary of v1.1.37.02: the window text of a ListBox, a
; Slider, an UpDown, a Tab and a ListView made with a Text argument is
; empty (a Slider gains the text "0" when an UpDown follows it: the
; up-down writes its position into its buddy), and `WinGetText` answers
; every non-empty control text followed by a CRLF, the last one included.
; The answer of this probe is `probe-control-text.txt` next to it.

Gui, +Resize
Gui, Add, Slider, vSL, a slider
Gui, Add, UpDown, vUD, an up down
Gui, Add, ListBox, vLB, a list box
Gui, Add, Tab, vTB, one|two
Gui, Add, ListView, vLV, a list view
Gui, Show, , TheControls
WinGetText, o, TheControls
FileAppend, [%o%], %A_ScriptDir%/probe-control-text.txt
ExitApp
