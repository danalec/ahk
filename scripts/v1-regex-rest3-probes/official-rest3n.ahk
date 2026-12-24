#NoTrayIcon
; The characters of the Unicode 6.1 and the ones of the 6.0: the U+110D0
; was assigned by the 6.1 as a Lo and the U+1E8C0 by the 5.1; the U+2B740
; was assigned by the 7.0. The answers tell which version the tables of the
; pattern of the v1.1.37.02 are.
out := A_ScriptDir "\official-rest3n.official.txt"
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
ask("110d0-Lo", Chr(0x110D0), "\p{Lo}")
ask("110d0-Cn", Chr(0x110D0), "\p{Cn}")
ask("110d0-Sora", Chr(0x110D0), "\p{Sora}")
ask("10980-Mero", Chr(0x10980), "\p{Mero}")
ask("1e8c0-Cn", Chr(0x1E8C0), "\p{Cn}")
ask("2b740-Lo", Chr(0x2B740), "\p{Lo}")
ask("2b740-Cn", Chr(0x2B740), "\p{Cn}")
FileAppend, % "END`n", %out%
ExitApp
