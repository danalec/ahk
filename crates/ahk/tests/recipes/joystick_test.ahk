; The state of a joystick: the axes, the buttons, and the name of it.
;
; The recipe is the combination of the AHK_X11: the state of the keys of
; the machine, the tip that shows it, and the loop that reads it again.
; The names of the joysticks are the names of v2 as well: the state of a
; joystick is asked for with the `GetKeyState`.

; The joystick that is read.
joystick := 1

; The name of the joystick, and the number of its axes and of its
; buttons.
name := GetKeyState(joystick "JoyName")
axes := GetKeyState(joystick "JoyAxes")
buttons := GetKeyState(joystick "JoyButtons")

if axes == "" {
    ; A joystick that is not attached has no axes: the script says it
    ; and stops.
    FileAppend("the joystick " joystick " is not attached to the machine", "*")
} else {
    ; The state is read again and again, and the tip says it.
    SetTimer(Show, 100)

    Show() {
        global joystick
        global name
        global axes
        global buttons

        x := GetKeyState(joystick "JoyX")
        y := GetKeyState(joystick "JoyY")

        ; The buttons that are down.
        down := ""
        index := 1
        while index <= buttons {
            if GetKeyState(joystick "Joy" index)
                down := down " " index
            index += 1
        }

        ToolTip(name ":`nX" x " Y" y "`nbuttons down:" down)
    }
}
