#NoTrayIcon
; The items of the pending list of the v1 RegExMatch, one line each: the
; answer of the tree as it is before anything of the round was changed.
out := A_ScriptDir "\tree-before.txt"
FileDelete, %out%
log(s) {
    global out
    FileAppend, %s%`n, %out%
}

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
ask("propZ", " ", "\p{Z}")
ask("propXan", "a", "\p{Xan}")
ask("propLamp", "a", "\p{L&}")
ask("propNeg", "a", "\P{L}")
ask("propSingle", "a", "\pL")

; -- the UCP
ask("ucp", "a", "(*UCP)a")
ask("ucpd", Chr(0x663), "(*UCP)\d")
ask("ucpz", " ", "(*UCP)\p{Z}")

; -- the newline of the engine
ask("nl-keeps", "a`nb", "a.b")
ask("nl-multiline", "a`nb", "m)^b")

; -- the caseless outside the ASCII
ask("fold-e", Chr(0xC9), "i)" Chr(0xE9))
ask("fold-kelvin", Chr(0x212A), "i)k")
ask("fold-sharp", Chr(0xDF), "i)" Chr(0x1E9E))

; -- the ov of a character outside the BMP
hay := "a" . Chr(0xD83D) . Chr(0xDE00) . "b"
try {
    pos := RegExMatch(hay, "P).", ovp)
    FileAppend, % "ovunits|TAKEN|pos=" pos "|len=" ovp "|len1=" ovpLen1 "|pos1=" ovpPos1 "`n", %out%
} catch e {
    FileAppend, % "ovunits|REFUSED|" e.Message "`n", %out%
}

ExitApp
