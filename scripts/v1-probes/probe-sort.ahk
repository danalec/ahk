; The `Sort` of the v1: the options, the qsort of the C library of the
; machine, the callback of the `F` option, the unique count of the
; `ErrorLevel`, the random order of the `Random` option, and the `Random`
; command that seeds the generator.
;
; Measured on the binary of v1.1.37.02 and read in its source
; (`script2.cpp`, PerformSort; `mt19937ar-cok.cpp`):
; - the order of the equal items is the order that the qsort of the UCRT
;   leaves them in (`shortsort` up to eight items, the quicksort of the
;   median of three above it);
; - the `R` does not turn the equal items around;
; - the `U` writes the number of the omitted duplicates into `ErrorLevel`,
;   and leaves it alone otherwise;
; - the `F` names a function of the script of two or three parameters by
;   value, and any other name stops the sort and leaves the variable as
;   it was;
; - the `Random` option gives every item one `genrand_int31` number and
;   sorts by it with the qsort of the UCRT, and `Random, , Seed` seeds
;   the Mersenne Twister.
;
; The answer of this probe is `probe-sort.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-sort.txt

CmpCase(a, b) {
    if (a < b)
        return -1
    if (a > b)
        return 1
    return 0
}

CmpLength(a, b) {
    return StrLen(a) - StrLen(b)
}

CmpOffset(a, b, off) {
    global SeenOffsets
    SeenOffsets = %SeenOffsets%[%off%]
    return StrLen(a) - StrLen(b)
}

CmpEmpty(a, b) {
    return ""
}

CmpText(a, b) {
    if (a < b)
        return "1"
    if (a > b)
        return "-1"
    return "0"
}

CmpFloat(a, b) {
    if (a < b)
        return 0.9
    if (a > b)
        return -0.9
    return 0.0
}

OneParam(a) {
    return 0
}

FourParams(a, b, c, d) {
    return 0
}

ByRefFirst(ByRef a, b) {
    return 0
}

ByRefSecond(a, ByRef b) {
    return 0
}

Emit(label, text, el) {
    global SeenOffsets
    StringReplace, shown, text, `n, |, All
    StringReplace, shown, shown, `r, <CR>, All
    FileAppend, %label%=[%shown%];EL=%el%;Off=%SeenOffsets%`n, %A_ScriptDir%\probe-sort.txt
    SeenOffsets =
}

v = b`na`nC
ErrorLevel = 42
Sort, v
Emit("default", v, ErrorLevel)

v = b|a|C|B|A
Sort, v, D|
Emit("ci", v, ErrorLevel)

v = b|a|C|B|A
Sort, v, D|C
Emit("case", v, ErrorLevel)

v = b|a|C|B|A
Sort, v, D|R
Emit("reverse", v, ErrorLevel)

v = b|a|C|B|A
Sort, v, D|RC
Emit("reverse_case", v, ErrorLevel)

v = b|a|C|B|A
Sort, v, D|CL
Emit("locale", v, ErrorLevel)

v = 10|2|1|20|3
Sort, v, D|N
Emit("numeric", v, ErrorLevel)

v = 10|2|1|20|3
Sort, v, D|NR
Emit("numeric_reverse", v, ErrorLevel)

v = a10|b2|c1|d20
Sort, v, D|P2N
Emit("column_numeric", v, ErrorLevel)

v = a10|b2|c1|d20
Sort, v, D|P3
Emit("column_text", v, ErrorLevel)

v = dir\b.txt|other\a.txt|z\c.txt
Sort, v, D|\
Emit("naked", v, ErrorLevel)

v = b|a|b|a|b
ErrorLevel =
Sort, v, D|U
Emit("unique", v, ErrorLevel)

v = a|b|c
ErrorLevel = 55
Sort, v, D|U
Emit("unique_none", v, ErrorLevel)

v = a
ErrorLevel = 55
Sort, v, D|U
Emit("unique_one", v, ErrorLevel)

v =
ErrorLevel = 55
Sort, v, D|U
Emit("unique_empty", v, ErrorLevel)

v = b|a
Sort, v, D|U
Emit("unique_after_other", v, ErrorLevel)

v = b`na`n
Sort, v
Emit("trailing", v, ErrorLevel)

v = b`na`n
Sort, v, Z
Emit("z_option", v, ErrorLevel)

v = B`r`nA`r`nB`r`nA
ErrorLevel =
Sort, v, U
Emit("crlf_unique", v, ErrorLevel)

v = 5x`n3a`n5y`n3b`n5z`n3c`n5w`n3d`n5v`n3e`n5u`n3f
Sort, v, N
Emit("qsort_n", v, ErrorLevel)

v = 5x`n3a`n5y`n3b`n5z`n3c`n5w`n3d`n5v`n3e`n5u`n3f
Sort, v, NR
Emit("qsort_nr", v, ErrorLevel)

v = x1|y1|b2|a2|x1
ErrorLevel =
Sort, v, D|P2U
Emit("column_unique", v, ErrorLevel)

v = dir\b.txt|other\b.txt|z\a.txt
ErrorLevel =
Sort, v, D|\U
Emit("naked_unique", v, ErrorLevel)

v = b|a|c|d
ErrorLevel = 77
Sort, v, D|F CmpCase
Emit("udf", v, ErrorLevel)

v = long|aa|b|cccc|dd
ErrorLevel =
Sort, v, D|F CmpLength
Emit("udf_length", v, ErrorLevel)

v = long|aa|b|cccc|dd
ErrorLevel =
Sort, v, D|F CmpOffset
Emit("udf_offset", v, ErrorLevel)

v = b|a|c
ErrorLevel = 77
Sort, v, D|F NoSuch
Emit("udf_missing", v, ErrorLevel)

v = b|a|c
ErrorLevel = 77
Sort, v, D|F StrLen
Emit("udf_builtin", v, ErrorLevel)

v = b|a|c
ErrorLevel = 77
Sort, v, D|F OneParam
Emit("udf_bad1", v, ErrorLevel)

v = b|a|c
ErrorLevel = 77
Sort, v, D|F FourParams
Emit("udf_bad4", v, ErrorLevel)

v = b|a|c
ErrorLevel = 77
Sort, v, D|F ByRefFirst
Emit("udf_byref1", v, ErrorLevel)

v = b|a|c
ErrorLevel = 77
Sort, v, D|F ByRefSecond
Emit("udf_byref2", v, ErrorLevel)

v = b|a|b|a
ErrorLevel = 77
Sort, v, D|U F NoSuch
Emit("unique_then_badf", v, ErrorLevel)

v = b|a|b|a
ErrorLevel = 77
Sort, v, D|F NoSuch U
Emit("badf_then_unique", v, ErrorLevel)

v = b|a|x|a
ErrorLevel =
Sort, v, D|F CmpLength U
Emit("udf_unique", v, ErrorLevel)

v = b|a|c|d
Sort, v, D|F CmpEmpty
Emit("udf_empty", v, ErrorLevel)

v = b|a|c|d
Sort, v, D|F CmpText
Emit("udf_text", v, ErrorLevel)

v = b|a|c|d
Sort, v, D|F CmpFloat
Emit("udf_float", v, ErrorLevel)

v = 1.5|1.50|1e0|2|2.0|3
ErrorLevel = 77
Sort, v, D|NU
Emit("numeric_unique", v, ErrorLevel)

v = 1.5|1.50|1e0|2|2.0|3
ErrorLevel = 77
Sort, v, D|NUP2
Emit("numeric_column_unique", v, ErrorLevel)

v = b3|a1|c2
Sort, v, D|P0
Emit("p0", v, ErrorLevel)

v = b3|a1|c2
Sort, v, D|P-1
Emit("pminus1", v, ErrorLevel)

v = a|b|c
Sort, v, D|P2
Emit("p_short", v, ErrorLevel)

v = b2|a1|b1|a2
ErrorLevel = 77
Sort, v, D|P2U
Emit("p_unique_rule", v, ErrorLevel)

v =
ErrorLevel = 77
Sort, v
Emit("empty_no_u", v, ErrorLevel)

v = `na`n`n
ErrorLevel = 77
Sort, v, Z
Emit("blanks", v, ErrorLevel)

v = c|a|b|d|e|c|a|b|d|e|x|y
Random, , 12345
Sort, v, D|Random
Emit("random_seed", v, ErrorLevel)

v = c|a|b|d|e|c|a|b|d|e|x|y
Random, , 12345
Sort, v, D|Random F CmpCase
Emit("random_vs_udf", v, ErrorLevel)

v = c|a|b|d|e|c|a|b|d|e|x|y
ErrorLevel = 77
Random, , 12345
Sort, v, D|Random U
Emit("random_unique", v, ErrorLevel)

Random, , 12345
Random, a, 0, 1000000
Random, b, 0, 1000000
Random, c, 0, 1000000
Random, y, 0.0, 1.0
Random, z, -100, -50
Random, , 12345
Random, f, % 0.0, % 1.0
Random, , 12345
v0 := 0.0
v1 := 1.0
Random, g, %v0%, %v1%
FileAppend, random=%a%|%b%|%c%|%y%|%z%|%f%|%g%`n, %A_ScriptDir%\probe-sort.txt

; The bounds that are not a pure number are the names of variables of the
; v1, and a variable that holds nothing leaves the bound at its default.
Random, , 12345
Random, e1, 5abc, 5abc
Random, e2, abc, abc
Random, e3, 1+1, 1+1
Random, e4, 0x10, 0x10
Random, e5, 2.5abc, 2.5abc
FileAppend, random_edge=%e1%|%e2%|%e3%|%e4%|%e5%`n, %A_ScriptDir%\probe-sort.txt

ExitApp
