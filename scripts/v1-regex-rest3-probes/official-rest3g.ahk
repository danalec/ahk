#NoTrayIcon
; The convention of the newline of the two modes of v1.1.37.02: the default
; of the pattern, the `m)` of AutoHotkey and the `R)` that turns it off.
out := A_ScriptDir "\official-rest3g.official.txt"
FileDelete, %out%
lf := Chr(10)
cr := Chr(13)
crlf := Chr(13) . Chr(10)
vt := Chr(11)
nel := Chr(0x85)

ask(name, hay, p) {
    global out
    try {
        pos := RegExMatch(hay, p)
        FileAppend, % name "|pos=" pos "`n", %out%
    } catch e {
        FileAppend, % name "|REFUSED|" e.Message "`n", %out%
    }
}
ask("plain-caret-lf", "a" lf "b", "^b")
ask("plain-caret-crlf", "a" crlf "b", "^b")
ask("plain-dollar-lf", "a" lf "b", "a$")
ask("plain-dollar-crlf", "a" crlf "b", "a$")
ask("plain-dollar-end-lf", "a" lf, "a$")
ask("plain-dollar-end-crlf", "a" crlf, "a$")
ask("plain-dot-lf", "a" lf "b", "a.")
ask("plain-dot-crlf", "a" crlf "b", "a.")
ask("plain-dot-cr", "a" cr "b", "a.")
ask("dotstar-lf", "a" lf "b", "a.*b")
ask("dotstar-crlf", "a" crlf "b", "a.*b")
ask("m-caret-lf", "a" lf "b", "m)^b")
ask("m-caret-crlf", "a" crlf "b", "m)^b")
ask("m-dollar-lf", "a" lf "b", "m)a$")
ask("m-dollar-crlf", "a" crlf "b", "m)a$")
ask("m-dot-lf", "a" lf "b", "m)a.")
ask("plain-caret-crlflf", "a" cr lf lf "b", "^b")
ask("plain-caret-just-lf", "a" lf "b", "(?-m)^b")
ask("class-newline", "a" crlf "b", "a[\r\n]b")
ask("class-dot", "a" crlf "b", "a[^x]b")
FileAppend, % "END`n", %out%
ExitApp
