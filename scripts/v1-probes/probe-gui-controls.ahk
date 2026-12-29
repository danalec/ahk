; the GUI of the v1 and its controls, measured against the tree
;
; The answer of this probe is the file `probe-gui-controls.txt` next to
; it: the text and the legend of the three controls that the window of
; the script carries.
;
; The place of a control is not printed: it is the place that the flow of
; the window gives it, and that is the measure of the fonts of the
; machine.
;
; The syntax of the `Gui, Add` is the one of the official: the options of
; the control and its text are two parameters, and the text of a button
; is the third one.

out := ""

Gui, +AlwaysOnTop
Gui, Add, Text, , hello control
Gui, Add, Edit, , the text of the edit
Gui, Add, Button, , OK
Gui, Show, w300 h120

GuiControlGet, static_value, , Static1
out .= "static-value: [" static_value "]`n"
GuiControlGet, static_caption, , Static1, Text
out .= "static-caption: [" static_caption "]`n"

GuiControlGet, edit_value, , Edit1
out .= "edit-value: [" edit_value "]`n"
GuiControlGet, edit_caption, , Edit1, Text
out .= "edit-caption: [" edit_caption "]`n"

GuiControlGet, button_value, , Button1
out .= "button-value: [" button_value "]`n"
GuiControlGet, button_caption, , Button1, Text
out .= "button-caption: [" button_caption "]`n"

FileAppend, %out%, %A_ScriptDir%/probe-gui-controls.txt
ExitApp
