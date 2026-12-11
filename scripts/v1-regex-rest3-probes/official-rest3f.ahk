#NoTrayIcon
; The answers of the v1.1.37.02 to the patterns of the newline, in the shape
; of the test v1_regex_newline.rs: the place of the match, counting from one.
out := A_ScriptDir "\official-rest3f.official.txt"
FileDelete, %out%
lf := Chr(10)
cr := Chr(13)
crlf := Chr(13) . Chr(10)
vt := Chr(11)
ff := Chr(12)
nel := Chr(0x85)
ls := Chr(0x2028)
ps := Chr(0x2029)

ask(name, hay, p) {
    global out
    try {
        pos := RegExMatch(hay, p)
        FileAppend, % name "|pos=" pos "`n", %out%
    } catch e {
        FileAppend, % name "|REFUSED|" e.Message "`n", %out%
    }
}

ask("m-paren-lf", "a" lf "b", "(?m)^b")
ask("m-paren-crlf", "a" crlf "b", "(?m)^b")
ask("m-stops-at-cr", "a" cr crlf "b", "(?m)^b")
ask("m-dollar-lf", "a" lf "b", "(?m)a$")
ask("m-dollar-crlf", "a" crlf "b", "(?m)a$")
ask("m-dot-lf", "a" lf "b", "(?m)a.")
ask("m-dot-vt", "a" vt "b", "(?m)a.")
ask("m-dot-nel", "a" nel "b", "(?m)a.")
ask("m-dot-ls", "a" ls "b", "(?m)a.")
ask("m-dot-ff", "a" ff "b", "(?m)a.")
ask("plain-dot-lf", "a" lf "b", "a.")
ask("plain-dot-crlf", "a" crlf "b", "a.")
ask("plain-dot-vt", "a" vt "b", "a.")
ask("plain-dot-nel", "a" nel "b", "a.")
ask("plain-caret", "a" lf "b", "^b")
ask("plain-dollar", "a" lf "b", "a$")
ask("plain-dollar-end", "a" lf, "a$")
ask("crlf-dollar-end", "a" crlf, "a$")
ask("plain-dollar-crlf", "a" crlf "b", "a$")
ask("verb-cr-dot", "a" cr "b", "(*CR)a.")
ask("verb-cr-lf-dot", "a" lf "b", "(*CR)a.")
ask("verb-lf-cr-dot", "a" cr "b", "(*LF)a.")
ask("verb-crlf-pair", "a" crlf "b", "(*CRLF)a.")
ask("verb-anycrlf-vt", "a" vt "b", "(*ANYCRLF)a.")
ask("verb-any-nel", "a" nel "b", "(*ANY)a.")
ask("verb-any-ls", "a" ls "b", "(*ANY)a.")
ask("verb-any-ps", "a" ps "b", "(*ANY)a.")
ask("verb-any-ff", "a" ff "b", "(*ANY)a.")
ask("verb-any-m-caret", "a" ls "b", "(*ANY)(?m)^b")
ask("verb-crlf-m-caret", "a" cr lf "b", "(*CRLF)(?m)^b")
ask("verb-crlf-m-caret-cr", "a" cr "b", "(*CRLF)(?m)^b")
ask("verb-lf-dollar", "a" vt "b", "(*LF)(?m)a$")
ask("verb-any-dollar", "a" vt "b", "(*ANY)(?m)a$")
FileAppend, % "END`n", %out%
ExitApp
