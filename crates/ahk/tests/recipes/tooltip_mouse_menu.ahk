; The middle button, held down, shows a menu at the place of the pointer.
;
; The recipe is the combination of the AHK_X11: the state of the button,
; the place of the pointer, the tip that says where the pointer is, and
; the menu that the tip carries.

; How long the button must be held for the menu to appear, in
; milliseconds.
delay := 200

; The menu of the recipe.
items := Menu()
items.Add("&First", (*) => FileAppend("first", "*"))
items.Add("&Second", (*) => FileAppend("second", "*"))

; The middle button shows the menu.
MButton::ShowMenu()

ShowMenu() {
    global delay
    global items

    ; The button must be held for the delay: a click is not a hold.
    held := 0
    while GetKeyState("MButton", "P") {
        held += 10
        Sleep(10)
    }
    if held < delay
        return

    ; The menu goes where the pointer is, and the tip says so.
    MouseGetPos(&x, &y)
    ToolTip("the menu of the script", x, y)
    items.Show(x, y)
}
