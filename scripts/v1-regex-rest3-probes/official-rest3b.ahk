#NoTrayIcon
; The cases that the test v1_regex_unicode.rs names and the first probe did
; not measure: the boundaries, the negation of a category, the `\p{L&}` of a
; digit and the name of a script. Measured on v1.1.37.02.
out := A_ScriptDir "\official-rest3b.official.txt"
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
ask("neg-digit", "7", "\P{L}")
ask("lamp-digit", "7", "\p{L&}")
ask("latin", "a", "\p{Latin}")
ask("greek-a", "a", "\p{Greek}")
ask("nanchored", "abc", "^\p{L}+$")
ask("run", "12abc", "\p{L}+")
ask("class-neg", "7", "[\p{Lu}]")
ask("ucp-negD", Chr(0x663), "(*UCP)\D")
ask("ucp-negW", Chr(0xE9), "(*UCP)\W")
ask("ucp-class", Chr(0x663), "(*UCP)[\d]")
ask("ucp-classneg", "a", "(*UCP)[^\d]")
ask("ucp-b-e9", Chr(0xE9), "(*UCP)\b" Chr(0xE9) "\b")
ask("b-e9", Chr(0xE9), "\b" Chr(0xE9) "\b")
ask("ucp-verb-mid", "ab", "a(*UCP)b")
ExitApp
