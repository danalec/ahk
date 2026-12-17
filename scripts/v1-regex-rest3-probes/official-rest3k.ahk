#NoTrayIcon
; The dot of a pattern of the v1 when it is asked at the line feed of a
; pair, and the anchors around the pair. Measured on v1.1.37.02.
out := A_ScriptDir "\official-rest3k.official.txt"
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
ask("dot-after-cr", "a" Chr(13) Chr(10) "b", Chr(13) ".")
ask("dot-after-cr-vt", "a" Chr(13) Chr(11) "b", Chr(13) ".")
ask("dot-in-pair-start", "a" Chr(13) Chr(10) "b", "a..")
ask("dot-star-pair", "a" Chr(13) Chr(10) "b", "a.*b")
ask("class-crlf-dot", "a" Chr(13) Chr(10) "b", "a[.]")
ask("neg-class-dot", "a" Chr(13) Chr(10) "b", "a[^x]")
FileAppend, % "END`n", %out%
ExitApp
