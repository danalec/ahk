#NoTrayIcon
; The `m` of the options of AutoHotkey alone, with the convention of the
; newline that the v1 has by default. Measured on v1.1.37.02.
out := A_ScriptDir "\official-rest3h.official.txt"
FileDelete, %out%
lf := Chr(10)
cr := Chr(13)
crlf := Chr(13) . Chr(10)
ask(name, hay, p) {
    global out
    try {
        pos := RegExMatch(hay, p)
        FileAppend, % name "|pos=" pos "`n", %out%
    } catch e {
        FileAppend, % name "|REFUSED|" e.Message "`n", %out%
    }
}
ask("m-caret-lf", "a" lf "b", "m)^b")
ask("m-caret-crlf", "a" crlf "b", "m)^b")
ask("m-dollar-lf", "a" lf "b", "m)a$")
ask("m-dollar-crlf", "a" crlf "b", "m)a$")
ask("m-dot-crlf", "a" crlf "b", "m)a.")
ask("m-dot-lf", "a" lf "b", "m)a.")
ask("m-end-lf", "a" lf, "m)a$")
ask("m-end-crlf", "a" crlf, "m)a$")
FileAppend, % "END`n", %out%
ExitApp
