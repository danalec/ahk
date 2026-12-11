#NoTrayIcon
; The answers of the tree to the table of the probe official-rest3, for the
; comparison of the round. The output is a file of its own.
out := A_ScriptDir "\tree-rest3.txt"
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
ask("ucp", "a", "(*UCP)a")
ask("ucpd-663", Chr(0x663), "(*UCP)\d")
ask("ucpz", " ", "(*UCP)\p{Z}")
ask("ucpw-e9", Chr(0xE9), "(*UCP)\w")
ask("nl-keeps", "a`nb", "a.b")
ask("nl-multiline", "a`nb", "m)^b")
ask("nl-crlf-multiline", "a`r`nb", "m)^b")
ask("fold-e", Chr(0xC9), "i)" Chr(0xE9))
ask("fold-kelvin", Chr(0x212A), "i)k")
ask("fold-sharp", Chr(0xDF), "i)" Chr(0x1E9E))
ask("fold-dz", Chr(0x1C5), "i)" Chr(0x1C4))
hay := "a" . Chr(0xD83D) . Chr(0xDE00) . "b"
try {
    pos := RegExMatch(hay, "P).", ovp)
    FileAppend, % "ovunits|TAKEN|pos=" pos "|len=" ovp "|len1=" ovpLen1 "|pos1=" ovpPos1 "`n", %out%
} catch e {
    FileAppend, % "ovunits|REFUSED|" e.Message "`n", %out%
}
ExitApp
