; The floor division of the v1: the whole numbers divide toward zero and
; the float branch is the floor of the quotient and always a float.
;
; Measured on the binary of v1.1.37.02 and read in `script_expression.cpp`
; (`SYM_FLOORDIVIDE`): `-5//2` is -2 and `5//-2` is -2 (the division of
; two whole numbers toward zero), while `-5.5//2` is `-3.000000` and
; `5.5//2` is `2.000000` (the `qmathFloor` of the quotient).
;
; The answer of this probe is `probe-floor-div.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-floor-div.txt
out := "fd=" (-5//2) "|" (5//-2) "|" (-5//-2) "|" (5.5//2) "|" (-5.5//2) "|" (5//2.5) "|" (0//2) "`n"
FileAppend, %out%, %A_ScriptDir%\probe-floor-div.txt
ExitApp
