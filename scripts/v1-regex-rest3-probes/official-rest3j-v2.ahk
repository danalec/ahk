#NoTrayIcon
; The caseless of the v2.0.33 outside the ASCII, for the comparison of the
; fold that the v1.1.37.02 does with the one of the v2. The place of the
; match is the whole answer.
out := A_ScriptDir "\official-rest3j-v2.official.txt"
try FileDelete(out)
ask(name, hay, p) {
    global out
    try {
        pos := RegExMatch(hay, p)
        FileAppend(name "|TAKEN|pos=" pos "`n", out)
    } catch as e {
        FileAppend(name "|REFUSED|" e.Message "`n", out)
    }
}
ask("fold-e", Chr(0xC9), "i)" Chr(0xE9))
ask("fold-sharp", Chr(0xDF), "i)" Chr(0x1E9E))
ask("fold-kelvin", Chr(0x212A), "i)k")
ask("fold-kelvin-pattern", "k", "i)" Chr(0x212A))
ask("fold-dz", Chr(0x1C5), "i)" Chr(0x1C4))
ask("fold-final-sigma", Chr(0x3C2), "i)" Chr(0x3C3))
FileAppend("END`n", out)
ExitApp
