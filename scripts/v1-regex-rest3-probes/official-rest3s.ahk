#NoTrayIcon
; The dot of a pattern whose convention is named by a verb, on a pair: the
; old table of the tree says that the dot takes neither the carriage return
; of a pair nor the line feed of it. Measured on v1.1.37.02.
out := A_ScriptDir "\official-rest3s.official.txt"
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
pair := Chr(13) Chr(10)
ask("crlf-dot-pair", pair, "(*CRLF).")
ask("crlf-dot-pair-b", pair . "b", "(*CRLF).")
ask("crlf-dot-after-cr", pair, "(*CRLF)" Chr(13) ".")
ask("cr-dot-pair", pair, "(*CR).")
ask("lf-dot-pair", pair, "(*LF).")
ask("plain-dot-pair", pair, ".")
ask("crlf-lf", pair, "(*CRLF)" Chr(10))
FileAppend, % "END`n", %out%
ExitApp
