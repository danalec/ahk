#NoTrayIcon
; The convention of the newline of the v1.1.37.02: the `(?m)` and the `m)`
; of AutoHotkey, the dot, the `^` and the `$`, and the `(*CR)`, `(*LF)`,
; `(*CRLF)`, `(*ANYCRLF)` and `(*ANY)` of the start of the pattern.
out := A_ScriptDir "\official-rest3e.official.txt"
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
lf := Chr(10)
cr := Chr(13)
crlf := Chr(13) . Chr(10)
vt := Chr(11)
ff := Chr(12)
nel := Chr(0x85)
ls := Chr(0x2028)

ask("m-paren", "a" lf "b", "(?m)^b")
ask("m-ahk", "a" lf "b", "m)^b")
ask("m-crlf-paren", "a" crlf "b", "(?m)^b")
ask("m-crlf-ahk", "a" crlf "b", "m)^b")
ask("m-cr-only", "a" cr crlf "b", "(?m)^b")
ask("dollar-paren", "a" lf "b", "(?m)a$")
ask("dollar-ahk", "a" lf "b", "m)a$")
ask("anchors-plain", "a" lf "b", "^b")
ask("anchors-plain-dollar", "a" lf "b", "a$")
ask("dot-lf", "a" lf "b", "a.b")
ask("dot-crlf", "a" crlf "b", "a.b")
ask("dot-vt", "a" vt "b", "a.b")
ask("dot-all-s", "a" lf "b", "s)a.b")
ask("dot-all-paren", "a" lf "b", "(?s)a.b")
ask("anchors-none", "b", "^b$")
ask("cr-verb-dot", "a" cr "b", "(*CR)a.b")
ask("lf-verb-dot", "a" lf "b", "(*LF)a.b")
ask("anycrlf-vt", "a" vt "b", "(*ANYCRLF)a.b")
ask("any-verb-nel", "a" nel "b", "(*ANY)a.b")
ask("any-verb-ls", "a" ls "b", "(*ANY)a.b")
FileAppend, % "END`n", %out%
ExitApp
