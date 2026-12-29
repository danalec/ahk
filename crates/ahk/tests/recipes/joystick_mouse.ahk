; A joystick is a mouse: the axes of it move the pointer, and the
; buttons of it are the buttons of the mouse.
;
; The recipe is the combination of the AHK_X11: the state of the keys of
; the machine, the place of the pointer, and the timer that watches the
; joystick.

; The joystick that is read, and the button of it that is the left button
; of the mouse.
joystick := 1
buttonLeft := 1

; The axes of the joystick move the pointer faster.
multiplier := 0.4

; The displacement that the joystick needs before the pointer moves.
threshold := 3

; Whether the button of the joystick is down.
down := false

; The timer watches the joystick.
SetTimer(Watch, 10)

Watch() {
    global joystick
    global buttonLeft
    global multiplier
    global threshold
    global down

    x := GetKeyState(joystick "JoyX")
    y := GetKeyState(joystick "JoyY")

    ; A joystick that is not attached moves nothing.
    if x == "" || y == ""
        return

    ; The pointer moves by the displacement of the joystick, and not
    ; before it passes the threshold.
    deltaX := x > 50 + threshold ? x - (50 + threshold) : (x < 50 - threshold ? x - (50 - threshold) : 0)
    deltaY := y > 50 + threshold ? y - (50 + threshold) : (y < 50 - threshold ? y - (50 - threshold) : 0)

    if deltaX != 0 || deltaY != 0
        MouseMove(deltaX * multiplier, deltaY * multiplier, , "R")

    ; The button of the joystick is the button of the mouse: it goes down
    ; while it is down, and comes up when it is not.
    pressed := GetKeyState(joystick "Joy" buttonLeft) != ""
    if pressed != down {
        down := pressed
        MouseClick("Left", , , , pressed ? "D" : "U")
    }
}
