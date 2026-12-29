; StringUpper and StringLower of the v1 with the letter T: the title case
;
; Measured on the binary of v1.1.37.02: `hello world` in the title case is
; `Hello World` for the two of them; a third parameter that is not the "T"
; is ignored (`HELLO WORLD`); a word begins after a whitespace, and a "-"
; or an apostrophe does not begin one (`Hello World-foo's Bar_baz`); a
; digit before the first letter does not take it away (`A1b 2C 3D`).
; The case of the title is the case of the letters of the machine and not
; of the ASCII alone (`util.h`, StrToTitleCase): the "x" between the two
; accented letters is the lower one, and the accented letters take the
; upper and the lower case of the locale.
;
; The answer of this probe is `probe-stringcase.txt` next to it.

s := "hello world"
StringUpper, o1, s, T
StringLower, o2, s, T
StringUpper, o3, s, x
s4 := "hello WORLD-foo's bar_baz"
StringUpper, o4, s4, T
s5 := "a1b 2c 3d"
StringUpper, o5, s5, T
s6 := Chr(233) . "x" . Chr(201) . "Y"
StringUpper, o6, s6, T
StringLower, o7, s6, T
StringUpper, o8, s6
StringLower, o9, s6
out := "o1=" o1 "`no2=" o2 "`no3=" o3 "`no4=" o4 "`no5=" o5 "`n"
out .= "o6=" Asc(o6) "," Asc(SubStr(o6,2,1)) "," Asc(SubStr(o6,3,1)) "," Asc(SubStr(o6,4,1)) "`n"
out .= "o7=" Asc(o7) "," Asc(SubStr(o7,2,1)) "," Asc(SubStr(o7,3,1)) "," Asc(SubStr(o7,4,1)) "`n"
out .= "o8=" Asc(o8) "," Asc(SubStr(o8,2,1)) "," Asc(SubStr(o8,3,1)) "," Asc(SubStr(o8,4,1)) "`n"
out .= "o9=" Asc(o9) "," Asc(SubStr(o9,2,1)) "," Asc(SubStr(o9,3,1)) "," Asc(SubStr(o9,4,1)) "`n"
FileAppend, %out%, %A_ScriptDir%/probe-stringcase.txt
ExitApp
