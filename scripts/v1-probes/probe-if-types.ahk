; The `if var is Type`, `if var in` and `if var contains` of the v1.
;
; Measured on the binary of v1.1.37.02 and read in its source
; (`script.cpp`, ACT_IFIS; `util.cpp`, IsPureNumeric; `util.h`, the
; `aisalpha`/`aisalnum`/`aisupper`/`aislower` and `cis*` macros):
; - the empty text is digit, xdigit, alpha, upper, lower, alnum and space;
; - the number, the integer and the float follow IsPureNumeric: the sign,
;   the hex 0x and the spaces and tabs around are taken, and the float
;   has a point and an exponent after a digit;
; - the letters of alpha, alnum, upper and lower are the ASCII letters
;   unless StringCaseSense is Locale, and the letters of the machine when
;   it is;
; - the list of `in` and the text of `contains` follow the sense of the
;   case.
;
; The answer of this probe is `probe-if-types.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-if-types.txt
out := ""
Test(type, value) {
    global out
    result := ""
    if value is %type%
        result .= "Y"
    if value is not %type%
        result .= "N"
    out .= type . "[" . value . "]=" . result . ";"
}
for i, v in ["5", " 5 ", "5.0", "0x10", "-3", "5abc", "", "1e2", "+5", "1.5e2", "1.5e+2", "1.5e", "1.5e+", "1.5e2e3", "1.5e2e+3", "5.", ".5", "+.5", "-.5", "5 6", " 5.0 ", "0x", "0x1.", "5..5", "0x1e2", "1.5E2", "abc", "abc1", "ABC1", "AbC", "123", "123456", "20260101", "  ", " a", "1aF", "g"]
{
    Test("integer", v)
    Test("float", v)
    Test("number", v)
    Test("alpha", v)
    Test("alnum", v)
    Test("digit", v)
    Test("xdigit", v)
    Test("upper", v)
    Test("lower", v)
    Test("space", v)
    Test("time", v)
    Test("date", v)
    out .= "`n"
}
out .= "---`n"
StringCaseSense, Locale
for i, v in [Chr(233), Chr(201), "abc", "ABC", "a1", "123"]
{
    Test("alpha", v)
    Test("alnum", v)
    Test("upper", v)
    Test("lower", v)
    out .= "`n"
}
StringCaseSense, Off
out .= "---`n"
for i, v in ["a", "b", "ab", "abc", "A", "1", "a,b", "a b"]
{
    in1 := ""
    if v in a,b,c
        in1 .= "Y"
    if v not in a,b,c
        in1 .= "N"
    in2 := ""
    if v contains b
        in2 .= "Y"
    if v not contains b
        in2 .= "N"
    out .= "[" . v . "]" . in1 . "|" . in2 . "`n"
}
FileAppend, %out%, %A_ScriptDir%\probe-if-types.txt
ExitApp
