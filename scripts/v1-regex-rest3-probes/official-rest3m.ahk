#NoTrayIcon
; The U+20BA was assigned by the Unicode 6.2 and the U+20B9 by the 6.0: the
; two of them tell the tables of the 6.1 from the ones of the 6.2.
out := A_ScriptDir "\official-rest3m.official.txt"
FileDelete, %out%
ask(name, hay, p) {
    global out
    try {
        pos := RegExMatch(hay, p, ov)
        FileAppend, % name "|TAKEN|pos=" pos "`n", %out%
    } catch e {
        FileAppend, % name "|REFUSED|" e.Message "`n", %out%
    }
}
ask("20ba-Sc", Chr(0x20BA), "\p{Sc}")
ask("20b9-Sc", Chr(0x20B9), "\p{Sc}")
ask("20ba-Cn", Chr(0x20BA), "\p{Cn}")
FileAppend, % "END`n", %out%
ExitApp
