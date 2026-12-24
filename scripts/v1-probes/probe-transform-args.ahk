; The parameters of the Transform of the v1: the sub-commands whose third
; and fourth parameters are expressions and the ones whose text is read as
; it is, and the arithmetic of the sub-commands whose result is a float or
; a whole number.
;
; Measured on the binary of v1.1.37.02 (`script.cpp`, ArgIsNumeric and the
; handling of ACT_TRANSFORM, and `script2.cpp`, the Transform):
; - The Asc, the Deref and the Html read their text as it is: the "A"
;   finishes the text of the variable and the Asc of it is 65, and the
;   quotes of "A" are a part of the text (34).
; - The other sub-commands take the third and the fourth parameter as
;   expressions: the Mod, Pow, Sqrt, Round, Chr and the bit sub-commands
;   read the variable, the arithmetic and the call of a function.
; - The number of a value is the double of ATOF: the hex of the text and
;   the float of the C library at its start -- the "5abc" from a variable
;   is 5, the "1e1" of a quoted text is 10 -- and a text without a number
;   is zero.
; - The Mod gives a fraction when one of the two is one (5.5 by 2 is
;   "1.500000"), and blank when the divisor is zero or not a number; the
;   Pow of a negative base and a whole exponent is the signed power, and
;   the one of the zero and a negative exponent is blank.
; - The Chr takes the code unit of the UTF-16 text of the machine: a code
;   between 1 and 65535 is a code unit of the text, and the zero and the
;   code out of the range are blank.
; - The BitNot is of 32 bits when the number is not negative and fits in
;   32, and of 64 otherwise: the BitNot of 0x100000000 is -4294967297.
; - The sub-command from a variable that the v1 does not know makes the
;   output blank, and the one that is written is refused at the load.
;
; The answer of this probe is `probe-transform-args.txt` next to it.

#Requires AutoHotkey v1.1
out := ""
A := "XYZ"
sh := 2
x := 6
neg := -2
Transform, r1, Asc, A
Transform, r2, Asc, "A"
Transform, r3, Asc, B
Transform, r4, Abs, A
Transform, r5, Abs, -5.50
Transform, r6, Abs, "  -5 "
Transform, r7, Mod, x, 4
Transform, r8, Mod, 5, x
Transform, r9, Pow, 2, sh
Transform, r10, Sqrt, x
Transform, r11, Pow, 2+1, 2
Transform, r12, Mod, 10-4, 4
Transform, r13, Sqrt, 2+2
Transform, r14, Pow, neg, 3
Transform, r15, Pow, neg, 2.5
Transform, r16, Pow, neg, 2
Transform, r17, Pow, 0, neg
Transform, r18, Mod, neg, 4
Transform, r19, Mod, 5, % 1+1
Transform, r20, Round, 5, 1
Transform, r21, Round, 2.55, 1
Transform, r22, Round, 1.5e1, 1
Transform, r23, Round, 2.55, "1"
Transform, r24, Mod, 5, "1e1"
Transform, r25, Sqrt, "4"
Transform, r26, Sqrt, % "4"
Transform, r27, BitNot, -1
Transform, r28, BitNot, 0x100000000
Transform, r29, BitNot, 0
Transform, r30, BitShiftLeft, 1, 40
Transform, r31, BitAnd, 0xFF, 0x0F
Transform, r32, Pow, 1e1, 2
Transform, r33, Pow, abc, 2
Transform, r34, Pow, 2, abc
Transform, r35, Mod, abc, 2.5
Transform, r36, Mod, 5, abc
Transform, r37, Mod, 5.5, "2abc"
Transform, r38, Ceil, 1.2
Transform, r39, Floor, -1.2
Transform, r40, Abs, "  -5 "
Transform, r41, Round, -2.55, 1
Transform, r42, Sqrt, x + 10
Transform, r43, Pow, 2, sh * 2
Transform, r44, BitShiftLeft, 1, 2 + 1
sub := "Bogus"
Transform, r45, %sub%, 1
z := 0
Transform, r46, Mod, 5, z
Transform, r47, Mod, 5, % 2-2
c := 300
Transform, r48, Chr, c
c := 0
Transform, r49, Chr, c
x := "5abc"
Transform, r50, Sqrt, %x%
x := "  -12.5xyz"
Transform, r51, Abs, %x%
x := "1e1"
Transform, r52, BitNot, x
x := 3
Transform, r53, Mod, 5, x - 3
em := "a" . Chr(0x1F600) . "b"
Transform, r54, Asc, em
out := r1 "|" r2 "|" r3 "|" r4 "|" r5 "|" r6 "|" r7 "|" r8 "|" r9 "|" r10 "|" r11 "|" r12 "|" r13 "|" r14 "|" r15 "|" r16 "|" r17 "|" r18 "|" r19 "|" r20 "`n"
out .= r21 "|" r22 "|" r23 "|" r24 "|" r25 "|" r26 "|" r27 "|" r28 "|" r29 "|" r30 "|" r31 "|" r32 "|" r33 "|" r34 "|" r35 "|" r36 "|" r37 "|" r38 "|" r39 "|" r40 "`n"
out .= r41 "|" r42 "|" r43 "|" r44 "|" r45 "|" r46 "|" r47 "|" r49 "|" r50 "|" r51 "|" r52 "|" r53 "|" r54 "|a48=" Asc(r48)
FileAppend, %out%, %A_ScriptDir%\probe-transform-args.txt
ExitApp
