#NoTrayIcon
; The cases that the round measures itself: the direction of the caseless
; fold outside the ASCII, the place of a newline of the pair, and the
; output variable of a character outside the BMP. Measured on v1.1.37.02.
out := A_ScriptDir "\official-rest3j.official.txt"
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

; -- the direction of the caseless fold outside the ASCII
ask("fold-kelvin-pattern", "k", "i)" Chr(0x212A))
ask("fold-kelvin-upper", Chr(0x212A), "i)K")
ask("fold-kelvin-class", Chr(0x212A), "i)[k]")
ask("fold-e-class", Chr(0xC9), "i)[" Chr(0xE9) "]")
ask("fold-sharp-rev", Chr(0x1E9E), "i)" Chr(0xDF))
ask("fold-dz-rev", Chr(0x1C4), "i)" Chr(0x1C5))
ask("fold-final-sigma", Chr(0x3C2), "i)" Chr(0x3C3))
ask("fold-backref", "aA", "i)(a)\1")
ask("fold-same-upper", Chr(0xC9), "i)" Chr(0xC9))

; -- the newline of the convention in the middle of a pair
ask("m-caret-between", "a" Chr(13) Chr(10) "b", "m)^" Chr(10))
ask("m-dollar-before-lf", "a" Chr(13) Chr(10) "b", "m)" Chr(13) "$")
ask("dollar-before-cr", "a" Chr(13), "a$")
ask("dollar-before-crlf-lf", "a" Chr(13) Chr(10), "a" Chr(13) "$")

; -- the output variable of a character outside the BMP
hay := "a" . Chr(0xD83D) . Chr(0xDE00) . "b"
ask("ov-after-bmp", hay, "b")
ask("ov-the-pair", hay, Chr(0xD83D) . Chr(0xDE00))
ask("ov-from-the-pair", hay, "P).", 2)
try {
    pos := RegExMatch(hay, "O).", m, 2)
    FileAppend, % "ov-object|TAKEN|pos=" pos "|count=" m.Count "|pos1=" m.Pos(1) "|len1=" m.Len(1) "|value=[" m.Value(1) "]`n", %out%
} catch e {
    FileAppend, % "ov-object|REFUSED|" e.Message "`n", %out%
}
FileAppend, % "END`n", %out%
ExitApp
