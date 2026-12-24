; A window is dragged by its body, and not only by its title bar.
;
; The recipe is the combination of the AHK_X11: the place of the pointer,
; the place of the window, and the move of it. The middle button and the
; left button together are the drag, and a timer that follows the pointer
; moves the window while the button is down.

; Where the drag began, and the window that is dragged.
startX := 0
startY := 0
dragged := ""

; The middle button and the left button together drag the window.
MButton & LButton::BeginDrag()

BeginDrag() {
    global startX
    global startY
    global dragged

    MouseGetPos(&startX, &startY)
    dragged := WinGetID("A")

    ; The timer follows the pointer while the button is down.
    SetTimer(Drag, 10)
}

; The window follows the pointer while the button is down.
Drag() {
    global startX
    global startY
    global dragged

    ; The button came up: the drag is over.
    if !GetKeyState("LButton", "P") {
        SetTimer(Drag, 0)
        return
    }

    MouseGetPos(&x, &y)
    WinGetPos(&wx, &wy, , , "A")

    ; The window keeps its place on the screen: the delta of the pointer
    ; is the move of the window.
    WinMove(wx + x - startX, wy + y - startY, , , "A")

    startX := x
    startY := y
}
