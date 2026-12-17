; SetFormat of the v1: the number becomes its text when it goes into a
; variable, with the format that is in force at that moment, and a later
; SetFormat does not touch the text of the variable.
;
; Measured on the binary of v1.1.37.02:
; - `SetFormat, Integer, H` then `a := 255 + 0` keeps `0xFF` after the
;   format returns to "D"; `b := 2 + 3` keeps `0x5`; `c += 1` and `c++`
;   keep `0x2`; the legacy `Legacy = 255` keeps `0xFF`; `StringLen` writes
;   `0x5`; a function argument freezes at the call (`r=0x5`) even when the
;   function turns the format back to "D" inside.
; - `SetFormat, Float, 0.2` then `g := 3.14159 + 0` keeps `3.14`,
;   and `SetFormat, Float, 0.4` then `h := 3.14159 + 0` keeps `3.1416`.
; - `i := 1 / 3` under the default "0.6" keeps `0.333333` after the
;   format changes, and `p := 2 + 3` under the default keeps `5` after
;   the integer format turns to "H".
; - The property of an object does not freeze: `o.p := 255 + 0` under
;   "H" prints `0xFF` under "H" and `255` under "D".
;
; The answer of this probe is `probe-setformat.txt` next to it.

p := 2 + 3
i := 1 / 3
SetFormat, Float, 0.2
g := 3.14159 + 0
SetFormat, Float, 0.4
h := 3.14159 + 0
SetFormat, Float, 0.6
SetFormat, Integer, H
a := 255 + 0
b := 2 + 3
c := 1
c += 1
d := 1
d++
e := "0x10"
e += 1
Legacy = 255
hello := "world"
StringLen, n, hello
o := {}
o.p := 255 + 0
r := fn(2 + 3)
FileAppend, % "p=" p " a=" a " b=" b " c=" c " d=" d " e=" e " Legacy=" Legacy " n=" n " op=" o.p " r=" r "`n", %A_ScriptDir%/probe-setformat.txt
FileAppend, % "g=" g " h=" h " i=" i "`n", %A_ScriptDir%/probe-setformat.txt
ExitApp
fn(n) {
    SetFormat, Integer, D
    return n
}
