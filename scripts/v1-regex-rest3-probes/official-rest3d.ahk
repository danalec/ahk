#NoTrayIcon
; The corners of the properties and of the `(*UCP)` that the test names, and
; the `\v` of the `` `s `` convention of AutoHotkey. Measured on v1.1.37.02.
out := A_ScriptDir "\official-rest3d.official.txt"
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
ask("ucp-s-nbsp", Chr(0xA0), "(*UCP)\s")
ask("ucp-s-tab", Chr(9), "(*UCP)\s")
ask("ucp-s-vt", Chr(0xB), "(*UCP)\s")
ask("s-vt", Chr(0xB), "\s")
ask("v-vt", Chr(0xB), "\v")
ask("v-space", " ", "\v")
ask("v-2028", Chr(0x2028), "\v")
ask("xan-mark", Chr(0x300), "\p{Xan}")
ask("xps", " ", "\p{Xps}")
ask("xwd", "_", "\p{Xwd}")
ask("xwd-a", "a", "\p{Xwd}")
ask("grp-property", "ab", "(\p{L})+")
ask("ucp-w-class", Chr(0xE9), "(*UCP)[\w]")
ask("prop-in-class-range", "a", "[\p{L}-z]")
ExitApp
