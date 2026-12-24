; The text of a number in the arguments of a built-in function of the v1
; follows the SetFormat of the moment of the call.
;
; Measured on the binary of v1.1.37.02:
; - Under `SetFormat, Integer, H`, `StrLen(255 + 0)` counts the text "0xFF"
;   (four characters, leaving "0x4" in the variable) and `SubStr(255 + 0,
;   1, 2)` is "0x"; the tree counted "255" (three) and cut "25".
; - Under `SetFormat, Float, 0.2`, `StrLen(1 / 3)` is four ("0.33"),
;   `SubStr(1 / 3, 1, 4)` is "0.33" and `InStr(1 / 3, "33")` is 3 ("0x3"
;   with the integer format H).
; - Under the default float format 0.6, `StrLen(1 / 3)` is eight
;   ("0.333333") and `SubStr(1 / 3, 1, 5)` is "0.333".
;
; The answer of this probe is `probe-text-arguments.txt` next to it.

#Requires AutoHotkey v1.1
SetFormat, Integer, H
a := StrLen(255 + 0)
b := SubStr(255 + 0, 1, 2)
SetFormat, Float, 0.2
c := StrLen(1 / 3)
d := SubStr(1 / 3, 1, 4)
e := InStr(1 / 3, "33")
SetFormat, Float, 0.6
SetFormat, Integer, D
g := StrLen(1 / 3)
h := SubStr(1 / 3, 1, 5)
FileAppend, % "a=" a " b=" b " c=" c " d=" d " e=" e " g=" g " h=" h "`n", %A_ScriptDir%/probe-text-arguments.txt
ExitApp
