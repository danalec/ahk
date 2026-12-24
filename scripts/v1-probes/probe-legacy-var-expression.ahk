; A legacy command parameter written with the percent sign and the space is
; an expression even when the command reads the name of a variable there,
; and the command reads the text of its value and not a variable of that
; name.
;
; Measured on the binary of v1.1.37.02:
; - With s := "abc" and t := "s": StringLen, n1, % s is 3, StringLen, n2,
;   % t is 1 (the text "s" is not dereferenced again), StringLen, n4,
;   % "xyz" is 3; StringLeft, l2, % s, 2 is "ab", and StringLeft, l3,
;   % t, 2 is "s".
; - Under SetFormat, Integer, H: StringLen, n3, % 255 + 0 counts "0xFF"
;   ("0x4") and StringLeft, l3, % 255 + 0, 3 is "0xF".
; - The name of the input variable takes the substitution of the v1:
;   with name := "s", StringLen, np, %name% is 3 and StringUpper, up,
;   %name% is "ABC".
; - An output variable that only holds substitutions takes the substituted
;   name: with abc := "hello", prefix := "dyn" and i := 1,
;   StringLen, %prefix%%i%, abc writes dyn1 = 5.
;
; The answer of this probe is `probe-legacy-var-expression.txt` next to it.

#Requires AutoHotkey v1.1
s := "abc"
t := "s"
SetFormat, Integer, H
StringLen, n3, % 255 + 0
StringLeft, l3, % 255 + 0, 3
SetFormat, Integer, D
StringLen, n1, % s
StringLen, n2, % t
StringLen, n4, % "xyz"
StringLeft, l1, s, 2
StringLeft, l2, % s, 2
name := "s"
StringLen, np, %name%
StringUpper, up, %name%
abc := "hello"
prefix := "dyn"
i := 1
StringLen, %prefix%%i%, abc
FileAppend, % "n1=" n1 " n2=" n2 " n3=" n3 " n4=" n4 " l1=" l1 " l2=" l2 " l3=" l3 " np=" np " up=" up " dyn1=" dyn1 "`n", %A_ScriptDir%/probe-legacy-var-expression.txt
ExitApp
