#NoTrayIcon
; The escapes that the engine read through the message of the properties:
; measured on the v1.1.37.02.
out := A_ScriptDir "\official-rest3c.official.txt"
FileDelete, %out%
ask(name, hay, p) {
    global out
    try {
        pos := RegExMatch(hay, p)
        FileAppend, % name "|TAKEN|pos=" pos "`n", %out%
    } catch e {
        FileAppend, % name "|REFUSED|" e.Message "`n", %out%
    }
}
ask("lt", "<", "\<")
ask("lt-a", "a", "\<")
ask("eq", "=", "\=")
ask("gt", ">", "\>")
ask("pL-of-a", "a", "\pL")
ExitApp
