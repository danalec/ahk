; The keyboard on the screen: a window with a button for every key, and
; the key that the user presses is the button that goes down.
;
; The recipe is the combination of the AHK_X11: the window of the script,
; the buttons that are in it, the hotkeys, and the click on the control.

; The keys of the keyboard, row by row.
rows := [
    ["1", "2", "3", "4", "5"],
    ["Q", "W", "E", "R", "T"],
    ["A", "S", "D", "F", "G"],
    ["Z", "X", "C", "V", "B"],
]

; The window of the keyboard, and the name of the button of every key.
keyboard := Gui("+ToolWindow")
buttons := Map()
for row in rows {
    for key in row {
        buttons[key] := keyboard.Add("Button", "w40 h30", key).ClassNN
    }
}
keyboard.Show()

; The key that the user presses is the button that goes down.
for row in rows {
    for key in row
        Hotkey(key, (*) => Pressed(key))
}

Pressed(key) {
    global buttons
    global keyboard

    ; The button of the key goes down, and comes up.
    ControlClick(buttons[key], keyboard.Title)
    ControlClick(buttons[key], keyboard.Title)
}
