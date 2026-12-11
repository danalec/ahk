#NoTrayIcon
; The answers of the official v1.1.37.02 for the items of the pending list
; that no earlier round measured: the properties, the `(*UCP)`, the newline
; of the engine, the caseless outside the ASCII, and the `ov` of a character
; outside the BMP.
out := A_ScriptDir "\official-rest3.official.txt"
FileDelete, %out%
ask(name, hay, p, ov := "") {
    global out
    try {
        if (ov = "")
            pos := RegExMatch(hay, p)
        else
            pos := RegExMatch(hay, p, ov)
        FileAppend, % name "|TAKEN|pos=" pos "|ov=[" (ov = "" ? "" : ov) "]`n", %out%
    } catch e {
        FileAppend, % name "|REFUSED|" e.Message "`n", %out%
    }
}

; -- the properties
ask("propL", "abc", "\p{L}")
ask("propGreek", Chr(0x3B1), "\p{Greek}")
ask("propLu", "A", "\p{Lu}")
ask("propNd", "7", "\p{Nd}")
ask("propNd-b2", Chr(0xB2), "\p{Nd}")
ask("propZ-tab", Chr(9), "\p{Z}")
ask("propZ-180e", Chr(0x180E), "\p{Z}")
ask("propXan-a", "a", "\p{Xan}")
ask("propLamp", "a", "\p{L&}")
ask("propNeg", "a", "\P{L}")
ask("propSingle", "a", "\pL")
ask("propClass", "a", "[\p{L}]")

; -- the UCP
ask("ucp", "a", "(*UCP)a")
ask("ucpd-663", Chr(0x663), "(*UCP)\d")
ask("ucpz", " ", "(*UCP)\p{Z}")
ask("ucpw-e9", Chr(0xE9), "(*UCP)\w")

; -- the newline of the engine
ask("nl-keeps", "a`nb", "a.b")
ask("nl-multiline", "a`nb", "m)^b")
ask("nl-crlf-multiline", "a`r`nb", "m)^b")

; -- the caseless outside the ASCII
ask("fold-e", Chr(0xC9), "i)" Chr(0xE9))
ask("fold-kelvin", Chr(0x212A), "i)k")
ask("fold-sharp", Chr(0xDF), "i)" Chr(0x1E9E))
ask("fold-dz", Chr(0x1C5), "i)" Chr(0x1C4))

; -- the ov of a character outside the BMP
hay := "a" . Chr(0xD83D) . Chr(0xDE00) . "b"
try {
    pos := RegExMatch(hay, "P).", ovp)
    FileAppend, % "ovunits|TAKEN|pos=" pos "|len=" ovp "|len1=" ovpLen1 "|pos1=" ovpPos1 "`n", %out%
} catch e {
    FileAppend, % "ovunits|REFUSED|" e.Message "`n", %out%
}

ExitApp
