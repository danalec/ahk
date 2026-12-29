; The numbers of the commands and of the Transform of the v1.
;
; Measured on the binary of v1.1.37.02:
; - The parameter that wants a number and comes from a variable reads the
;   number the way the command of the v1 reads it: the hex when the text
;   starts with "0x", and the digits at the start of the text otherwise --
;   the "1.5e1" is one, the "2.9" is two and the "2abc" is two.
; - The Transform Mod is a fraction when one of the two numbers is one:
;   the "5.5" by the "2" is "1.500000", the "5" by the "2.5" and the "-5"
;   by the "2.5" are "0.000000" and "-0.000000", and the "10" by the "3" is
;   the whole number one. The format of the floats of the script is the
;   one of the SetFormat.
; - The negative zero of the computation is printed with its sign: the
;   "0.0 * -1" is "-0.000000", within the default format of the floats.
;
; The answer of this probe is `probe-legacy-numbers.txt` next to it.

#Requires AutoHotkey v1.1
out := ""
z := 0.0 * -1
out .= "z=" z "`n"
Transform, m1, Mod, 5.5, 2
Transform, m2, Mod, 5, 2.5
Transform, m3, Mod, -5.5, 2
Transform, m4, Mod, 10, 3
Transform, m5, Mod, -5, 2.5
Transform, m6, Mod, 10.0, 3
Transform, m7, Mod, 0x10, 3
Transform, m8, Mod, abc, 2.5
Transform, m9, Mod, abc, 2
Transform, m10, Mod, 9223372036854775807, 3
Transform, m11, Mod, 100000000000000000000, 3
out .= "mod=" m1 "|" m2 "|" m3 "|" m4 "|" m5 "|" m6 "|" m7 "|" m8 "|" m9 "|" m10 "|" m11 "`n"
SetFormat, Float, 0.2
Transform, u1, Mod, 5.5, 2
out .= "u=" u1 "`n"
SetFormat, Float, 0.6
s6 := "abcdef"
out .= "nums=" SubStr(s6, "1.5e1") "|" SubStr(s6, "2.9") "|" SubStr(s6, "0x2") "|" InStr("abcabc", "a", "0", "1.5e1") "|" StrSplit(s6, "", "", "1.5e1").Length() "|" StrSplit(s6, "", "", "2.9").Length() "`n"
n := "1.5e1"
StringLeft, l1, s6, %n%
n := "2.9"
StringLeft, l2, s6, %n%
n := "0x2"
StringLeft, l3, s6, %n%
out .= "left=" l1 "|" l2 "|" l3 "`n"
m := "aXbXcX"
o2 := "1.5e1"
StringGetPos, k1, m, X, L1, %o2%
o3 := "2abc"
StringGetPos, k2, m, X, L1, %o3%
out .= "gp=" k1 "|" k2 "`n"
FileAppend, %out%, %A_ScriptDir%\probe-legacy-numbers.txt
ExitApp
