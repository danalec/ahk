; The occurrence, the direction, the offset and the place of the
; StringGetPos of the v1.
;
; Measured on the binary of v1.1.37.02:
; - The occurrence is "L" or "R", from the left or from the right, with the
;   number of the one that is wanted; the letter alone is the first one, and
;   the number that is alone ("1") is the first from the right. The number
;   after the letter is read the way the v1 reads a number of a command:
;   "L0x2" is the second from the left, "R2x" and "R+2" are the second from
;   the right.
; - The text that comes from a variable and is not an occurrence is the
;   first from the left ("2" and "X" are the first from the left), the "R "
;   with the space at the end is not an occurrence at all, and the leading
;   space of " R" is not an occurrence either (the first from the left).
; - The search does not overlap: the second occurrence of "FF" in "FFFF" is
;   the second pair from the left (two) and the first pair from the right
;   (zero), and there is no third one.
; - The empty needle is at the place zero whatever the direction and the
;   offset are, and the occurrence that is zero or less is no occurrence.
; - The places count the code units of the UTF-16 text: the "b" of
;   "a" . Chr(0x1F600) . "b" is at the place three.
; - The offset skips the units of the beginning (left) or of the end
;   (right), and a negative offset is zero.
;
; The answer of this probe is `probe-stringgetpos.txt` next to it.

#Requires AutoHotkey v1.1
out := ""
s := "aXbXcXaXbXcX"
StringGetPos, p0, s, X
StringGetPos, p1, s, X, L
StringGetPos, p2, s, X, R
StringGetPos, p3, s, X, L2
StringGetPos, p4, s, X, R2
StringGetPos, p5, s, X, L3
StringGetPos, p6, s, X, R3
StringGetPos, p7, s, X, R0
StringGetPos, p8, s, X, L0
StringGetPos, p9, s, X, 1
StringGetPos, p10, s, X, R2x
StringGetPos, p11, s, X, L0x2
StringGetPos, p12, s, X, R+2
StringGetPos, p13, s, X, R, 2
StringGetPos, p14, s, X, L, 3.9
out .= "gp=" p0 "|" p1 "|" p2 "|" p3 "|" p4 "|" p5 "|" p6 "|" p7 "|" p8 "|" p9 "|" p10 "|" p11 "|" p12 "|" p13 "|" p14 "`n"
o := "2"
StringGetPos, r0, s, X, %o%
o := "X"
StringGetPos, r1, s, X, %o%
o := "R"
StringGetPos, r2, s, X, %o%
o := "L2"
StringGetPos, r3, s, X, %o%
o := "R2x"
StringGetPos, r4, s, X, %o%
o := "R "
StringGetPos, r5, s, X, %o%
o := " R"
StringGetPos, r6, s, X, %o%
o := "1"
StringGetPos, r7, s, X, %o%
o := "12"
StringGetPos, r8, s, X, %o%
o := "0"
StringGetPos, r9, s, X, %o%
out .= "run=" r0 "|" r1 "|" r2 "|" r3 "|" r4 "|" r5 "|" r6 "|" r7 "|" r8 "|" r9 "`n"
ev := ""
f := "FFFF"
StringGetPos, o1, f, FF, L1
StringGetPos, o2, f, FF, L2
StringGetPos, o3, f, FF, L3
StringGetPos, o4, f, FF, R1
StringGetPos, o5, f, FF, R2
StringGetPos, o6, f, FF, R3
StringGetPos, o7, s, %ev%, L
StringGetPos, o8, s, %ev%, R
StringGetPos, o9, s, %ev%, L0
StringGetPos, o10, s, %ev%, L, 2
out .= "ov=" o1 "|" o2 "|" o3 "|" o4 "|" o5 "|" o6 "|" o7 "|" o8 "|" o9 "|" o10 "`n"
em := "a" . Chr(0x1F600) . "b"
StringGetPos, e1, em, b
StringGetPos, e2, em, a
StringGetPos, e3, em, b, R
out .= "em=" e1 "|" e2 "|" e3 "`n"
m := "aXbXcX"
StringGetPos, k1, m, X, R, 2
StringGetPos, k2, m, X, L, -2
StringGetPos, k3, m, X, L, 2abc
o2 := "1.5e1"
StringGetPos, k4, m, X, L1, %o2%
StringGetPos, k5, m, X, L1, 2 x
StringGetPos, k6, m, X, L1, 2-1
StringGetPos, k7, m, X, L2
out .= "off=" k1 "|" k2 "|" k3 "|" k4 "|" k5 "|" k6 "|" k7 "`n"
FileAppend, %out%, %A_ScriptDir%\probe-stringgetpos.txt
ExitApp
