#NoTrayIcon
; The escapes `\<` and `\>` of the v1.1.37.02: whether they are the boundary
; of a word, the letter, or nothing at all.
out := A_ScriptDir "\official-rest3o.official.txt"
FileDelete, %out%
ask(name, hay, p) {
    global out
    try {
        pos := RegExMatch(hay, p, ov)
        FileAppend, % name "|TAKEN|pos=" pos "|ov=[" ov "]`n", %out%
    } catch e {
        FileAppend, % name "|REFUSED|" e.Message "`n", %out%
    }
}
ask("lt-letter", "<", "\<")
ask("lt-word", "abc", "\<a")
ask("lt-mid", "abc", "b\<c")
ask("gt-letter", ">", "\>")
ask("gt-word", "abc", "c\>")
ask("eq-letter", "=", "\=")
ask("other-esc", "a", "\a")
FileAppend, % "END`n", %out%
ExitApp
