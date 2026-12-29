; The numbers and the math functions of the v1: the count of `Loop`, the hex
; of `IS_HEX`, the `ATOF` of the math functions and their negative zero, the
; digits of `Round`, and the tie of `Max` and `Min`.
;
; Measured on the binary of v1.1.37.02 and read in its source (`util.h`,
; `ATOF`, `ATOI`, `IsHex`; `script2.cpp`, `BIF_Round`, `BIF_FloorCeil`,
; `BIF_Mod`, `BIF_Abs`, `BIF_MinMax`, `BIF_SqrtLogLn`; `script.cpp`, the
; runtime decision of `ACT_LOOP`):
; - `IS_HEX` asks for a hexadecimal digit after the `0x`: `Loop, 0x` and
;   `Loop, 0xZZ` are file patterns, not the count of a loop, while
;   `Loop, 0x3` is three turns;
; - the math functions read their number through `ParamIndexToDouble` /
;   `ATOF`: the text is a double (the exponent does not need the point, a
;   number too big for the whole number stays a double, and `-0` keeps its
;   sign, while the negative hex zero is the positive zero);
; - `Round(x, n)` reads `n` through `ParamIndexToInt` (`ATOI`, which does not
;   read the exponent), and rounds by `floor(x*m + 0.5)` / `ceil(x*m - 0.5)`;
; - `Max` and `Min` compare the whole numbers among themselves and the floats
;   among themselves, and a tie between a whole number and a float answers the
;   float.
;
; The answer of this probe is `probe-math.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-math.txt
out := ""

; The count of the Loop and the hex of IS_HEX.
c := 0
Loop, 0x
    c += 1
out .= "loop_0x=" c "|"
c := 0
Loop, 0xZZ
    c += 1
out .= "loop_0xzz=" c "|"
c := 0
Loop, 0x3
    c += 1
out .= "loop_hex=" c "|"
c := 0
Loop, +3
    c += 1
out .= "loop_plus=" c "|"
c := 0
Loop, 2.7
    c += 1
out .= "loop_float=" c "|"
c := 0
Loop, 1+1
    c += 1
out .= "loop_expr=" c "|"
c := 0
Loop, -1
    c += 1
out .= "loop_neg=" c "`n"

; The ATOF of the math functions.
out .= "big=" Sqrt("99999999999999999999") "|" Sqrt("-99999999999999999999") "|" Sqrt("123456789012345678901234567890") "|" Sqrt("1e400") "`n"
out .= "hex=" Sqrt("0xFFFFFFFFFFFFFFFF") "|" Sqrt("-0x0") "|" Sqrt("  -0x10  ") "|" Sqrt("0x1z") "`n"
out .= "negzero=" Sqrt("-0") "|" Sin("-0") "|" Cos("-0") "|" Tan("-0") "|" Atan("-0") "|" ASin("-0") "|" ACos("-0") "`n"
out .= "negzero2=" Exp("-0") "|" Ln("-0") "|" Log("-0") "|" Sqrt("-0000000000000000000") "|" Sqrt("-0.0") "`n"
out .= "parse=" Sqrt("1e") "|" Sqrt("1.") "|" Sqrt(".5") "|" Sqrt("+4") "|" Sqrt(" 0x10 ") "|" Sqrt("0x") "`n"

; Round and its digits.
out .= "round=" Round(2.5) "|" Round(-2.5) "|" Round(1.2345) "|" Round(1.2345, 3) "|" Round(-1.2345, 3) "`n"
out .= "round_digits=" Round(1.23456, "1e2") "|" Round(1.23456, "2abc") "|" Round(1.23456, "1.9") "|" Round("-0", 2) "|" Round(1234, -2) "`n"
out .= "round_neg=" Round(-1.5, 0) "|" Round(1.5, 1) "|" Round("abc", 2) "|" Round(1.5, "-1") "|" Round(1.5, "-0") "|" Round(1234.567, "-2") "`n"

; Max and Min: the tie of a whole number and a float.
out .= "maxmin=" Max(1, 1.0) "|" Min(1, 1.0) "|" Max(2, 1.0) "|" Max(1, 2.0) "|" Min(1, 2.0) "|" Min(2, 1.0) "|" Max("1", "1.0") "`n"
out .= "maxmin2=" Max("1e2", 2) "|" Min("1e2", 2) "|" Max("5abc", 2) "|" Max(" 5 ", 2) "|" Max(9223372036854775807, 9.223372036854776e18) "`n"
out .= "maxmin3=" Max("-0", 0.0) "|" Min("-0", 0.0) "|" Max("0x10", 8) "`n"

; Mod and Abs.
out .= "mod=" Mod(5, 2) "|" Mod(-5, 2) "|" Mod(5, -2) "|" Mod(5.5, 2) "|" Mod(5, 0) "|" Mod("5abc", 2) "`n"
out .= "mod2=" Mod(-0.0, 2.0) "|" Mod("-0", 2) "|" Mod("0x10", "0x3") "|" Mod(9223372036854775807, 2) "|" Mod("1e2", 3) "`n"
out .= "abs=" Abs(-5) "|" Abs(-5.5) "|" Abs(" -0x10 ") "|" Abs("5abc") "|" Abs("-0") "|" Abs("-0.0") "|" Abs("-9223372036854775808") "`n"

; The domain and the whole numbers of the other functions.
out .= "log=" Log(100) "|" Ln(1) "|" Log(0) "|" Log(-1) "|" Exp(1000) "|" ASin(2) "|" ACos(-2) "|" Atan(1) "`n"
out .= "ceil=" Ceil(1.2) "|" Floor(1.8) "|" Ceil(-1.2) "|" Floor(-1.8) "|" Ceil("1.5abc") "|" Floor("abc") "`n"

FileAppend, %out%, %A_ScriptDir%\probe-math.txt
ExitApp
