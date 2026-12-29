#NoTrayIcon
; The answers of the tree to the table of the probe official-rest3q: the
; place where the search begins and the output variable, when the text holds
; a character outside the BMP.
out := A_ScriptDir "\tree-rest3q.txt"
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
ask("ascii-start-2", "abc", "b", 2)
ask("bmp-start-b-1", hay, "b", 1)
ask("bmp-start-b-2", hay, "b", 2)
ask("bmp-start-b-3", hay, "b", 3)
ask("bmp-start-b-4", hay, "b", 4)
ask("bmp-start-dot-2", hay, ".", 2)
ask("bmp-start-dot-3", hay, ".", 3)
ask("bmp-p-start-2", hay, "P).", 2)
ask("bmp-p-start-3", hay, "P).", 3)
ask("bmp-start-5", hay, "b", 5)
ask("bmp-neg-start", hay, "b", -1)
try {
    pos := RegExMatch(hay, "O).", m, 2)
    FileAppend, % "bmp-o-start-2|TAKEN|pos=" pos "|value=[" m.Value(1) "]|len=" m.Len(1) "|pos1=" m.Pos(1) "`n", %out%
} catch e {
    FileAppend, % "bmp-o-start-2|REFUSED|" e.Message "`n", %out%
}
FileAppend, % "END`n", %out%
ExitApp
