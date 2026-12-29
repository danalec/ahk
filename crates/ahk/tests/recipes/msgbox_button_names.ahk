; The names of the buttons of a dialog are changed.
;
; The recipe is the combination of the AHK_X11: the dialog, the controls
; that are in it, and the timer that waits for the dialog. The timer
; stops itself once the dialog is there.

; The title of the dialog whose buttons are renamed.
dialogTitle := "Add or Delete"

; The timer waits for the dialog.
SetTimer(Rename, 50)

Rename() {
    global dialogTitle

    ; The dialog is not there yet: keep waiting.
    if !WinExist(dialogTitle)
        return

    ; The dialog is there: the names of the buttons are changed and the
    ; timer stops.
    SetTimer(Rename, 0)
    ControlSetText("&Add", "Button1", dialogTitle)
    ControlSetText("&Delete", "Button2", dialogTitle)
}
