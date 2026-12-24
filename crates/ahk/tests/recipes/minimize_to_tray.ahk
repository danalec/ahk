; The window that has the focus is hidden, and put back from a menu.
;
; The recipe is the combination of the AHK_X11: the window that is hidden,
; the menu that holds the hidden ones, and the state that the script keeps
; between the two. The tree has no tray menu, and the menu of the recipe
; is a menu of its own: the hidden windows are the items of it.

; The windows that were hidden, by the number of them.
hidden := Map()

; The menu that holds the hidden windows.
tray := Menu()
tray.Add("&Restore all", RestoreAll)

; The hotkey hides the window that has the focus.
#h::Hide()

Hide() {
    global hidden
    global tray

    ; The number of the window is the key of the map, and the keys of a
    ; map are texts.
    number := WinGetID("A")
    id := number ""
    title := WinGetTitle("A")
    if title == ""
        title := "window " id

    WinHide("A")

    ; The item of the menu carries the title of the window and the
    ; number of it, so that the window is found again.
    hidden[id] := title
    tray.Add(title, (*) => Restore(id))
}

; One window is put back.
Restore(id) {
    global hidden

    WinShow("ahk_id " id)
    hidden.Delete(id)
}

; Every window that was hidden is put back.
RestoreAll() {
    global hidden

    for id, title in hidden
        WinShow("ahk_id " id)
    hidden.Clear()
}
