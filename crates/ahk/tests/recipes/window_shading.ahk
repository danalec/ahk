; The window that has the focus is rolled up to its title bar, and rolled
; back.
;
; The recipe is the combination of the AHK_X11: the place of a window, the
; move of it, and the state that the script keeps between the two. The
; height of every window that was rolled up is kept, and the windows are
; put back when the script ends.
;
; The state is the first thing of the script: the hotkey of v2 runs
; between the statements of the script, and the hotkey that rolls the
; window up finds the state of it there.

; The height of every window that was rolled up, by the number of it.
heights := Map()

; The hotkey rolls the window that has the focus, or unrolls it.
Toggle() {
    global heights

    ; The height that a rolled up window has.
    rolledHeight := 25

    ; The number of the window is the key of the map, and the keys of a
    ; map are texts.
    number := WinGetID("A")
    id := number ""

    if heights.Has(id) {
        ; The window was rolled up: put it back the way it was.
        WinMove(, , , heights[id], "A")
        heights.Delete(id)
        return
    }

    ; The height of the window, before it is rolled up.
    height := 0
    WinGetPos(, , , &height, "A")
    heights[id] := height
    WinMove(, , , rolledHeight, "A")
}

; Every window that was rolled up is put back.
RestoreAll(Reason, ExitCode) {
    global heights

    for id, height in heights
        WinMove(, , , height, "A")
    heights.Clear()
}

; The windows are put back when the script ends.
OnExit(RestoreAll)

#z::Toggle()

; The script waits for the hotkey.
Sleep(30)
