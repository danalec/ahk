#NoTrayIcon
; The `\p{^L}` of the v1.1.37.02: the negation that PCRE spells inside the
; braces.
out := A_ScriptDir "\official-rest3p.official.txt"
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
ask("caret-L-a", "a", "\p{^L}")
ask("caret-L-7", "7", "\p{^L}")
ask("caret-Any-a", "a", "\p{^Any}")
FileAppend, % "END`n", %out%
ExitApp
