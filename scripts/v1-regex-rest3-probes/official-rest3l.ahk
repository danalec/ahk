#NoTrayIcon
; Which version of the Unicode the tables of the pattern of the v1.1.37.02
; are: the characters that the versions 6.2, 6.3, 7.0.0 and 8.0.0 assigned
; or moved. Measured on v1.1.37.02.
out := A_ScriptDir "\official-rest3l.official.txt"
FileDelete, %out%
ask(name, hay, p) {
    global out
    try {
        pos := RegExMatch(hay, p, ov)
        FileAppend, % name "|TAKEN|pos=" pos "`n", %out%
    } catch e {
        FileAppend, % name "|REFUSED|" e.Message "`n", %out%
    }
}
; U+180E: a Zs up to the 6.2, a Cf from the 6.3.
ask("180e-Z", Chr(0x180E), "\p{Z}")
ask("180e-Cf", Chr(0x180E), "\p{Cf}")
; U+061C: assigned by the 6.3 as a Cf.
ask("061c-Cf", Chr(0x61C), "\p{Cf}")
; The 7.0.0 assigned the U+037F as a Lu, the U+20BD as a Sc, the U+0C80 as
; a Lo and the U+1F32D as a So.
ask("037f-Lu", Chr(0x37F), "\p{Lu}")
ask("20bd-Sc", Chr(0x20BD), "\p{Sc}")
ask("0c80-Lo", Chr(0xC80), "\p{Lo}")
ask("1f32d-So", Chr(0x1F32D), "\p{So}")
; The 8.0.0 assigned the U+08B6 as a Lo and the U+1C80 as a Ll.
ask("08b6-Lo", Chr(0x8B6), "\p{Lo}")
ask("1c80-Ll", Chr(0x1C80), "\p{Ll}")
; The 9.0.0 assigned the U+1E94B as a Lm? The U+1F6F7 as a So.
ask("1e94b-Lm", Chr(0x1E94B), "\p{Lm}")
ask("1f6f7-So", Chr(0x1F6F7), "\p{So}")
FileAppend, % "END`n", %out%
ExitApp
