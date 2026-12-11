#NoTrayIcon
; The length of a text that holds a character outside the BMP, the place
; that a start of it finds, and the place where a search from a negative
; one begins. Measured on v1.1.37.02.
out := A_ScriptDir "\official-rest3r.official.txt"
FileDelete, %out%
ask(name, hay, p, start := "") {
    global out
    try {
        if (start = "")
            pos := RegExMatch(hay, p, ov)
        else
            pos := RegExMatch(hay, p, ov, start)
        FileAppend, % name "|TAKEN|pos=" pos "|ov=[" ov "]`n", %out%
    } catch e {
        FileAppend, % name "|REFUSED|" e.Message "`n", %out%
    }
}
hay := "a" . Chr(0xD83D) . Chr(0xDE00) . "b"
FileAppend, % "strlen=" StrLen(hay) "|instr=" InStr(hay, "b") "`n", %out%
ask("start-0", hay, "b", 0)
ask("start-1", hay, "b", 1)
ask("start-2", hay, "b", 2)
ask("start-3", hay, "b", 3)
ask("start-4", hay, "b", 4)
ask("start-5", hay, "b", 5)
ask("start-6", hay, "b", 6)
ask("start-neg-1", hay, "b", -1)
ask("start-neg-2", hay, "b", -2)
ask("start-neg-3", hay, "b", -3)
ask("start-neg-4", hay, "b", -4)
ask("p-b-start-4", hay, "P)b", 4)
ask("p-b-start-2", hay, "P)b", 2)
FileAppend, % "END`n", %out%
ExitApp
