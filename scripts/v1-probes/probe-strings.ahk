; The string built-ins and the string conditionals of the v1: SubStr,
; StringUpper/Lower, Trim, StringLeft/Right, StringReplace and StrReplace,
; IfInString/IfNotInString, IfEqual/IfNotEqual, IfLess/IfGreater and the
; between form of the If.
;
; Measured on the binary of v1.1.37.02 and read in its source:
; - StringReplace sets the ErrorLevel to the number of the replacements
;   with "UseErrorLevel", and otherwise to zero when at least one
;   replacement was made and to one when none was made (`script2.cpp`,
;   Line::StringReplace);
; - the title case of StringUpper and StringLower is the case of the
;   letters of the machine and not of the ASCII alone (`util.h`,
;   StrToTitleCase).
;
; The answer of this probe is `probe-strings.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-strings.txt
out := ""
Record(label, text, el) {
    global out
    StringReplace, shown, text, `n, |, All
    out := out . label . "=[" . shown . "];EL=" . el . "`n"
}

; SubStr
s := "abcdef"
out .= "sub=" SubStr(s, 1) "|" SubStr(s, 2) "|" SubStr(s, 0) "|" SubStr(s, -2) "|" SubStr(s, 2, 3) "|" SubStr(s, 2, -1) "|" SubStr(s, -2, 1) "|" SubStr(s, 0, 2) "|" SubStr(s, 99) "|" SubStr(s, -99, 2) "|" SubStr(s, 2, 0) "|" SubStr(s, -1, -1) "`n"
; StringUpper / StringLower / StringTitleCase
u := "aBc dEf"
StringUpper, u1, u
StringLower, u2, u
StringUpper, u3, u, T
StringLower, u4, u, T
out .= "case=" u1 "|" u2 "|" u3 "|" u4 "`n"

; StringReplace command
r := "aXbXcX"
ErrorLevel = 55
StringReplace, r1, r, X, Y
out .= "replace1=" r1 ";EL=" ErrorLevel "`n"
ErrorLevel = 55
StringReplace, r2, r, X, Y, All
out .= "replaceall=" r2 ";EL=" ErrorLevel "`n"
ErrorLevel = 55
StringReplace, r3, r, x, Y, All
out .= "replace_ci=" r3 ";EL=" ErrorLevel "`n"
StringCaseSense, On
ErrorLevel = 55
StringReplace, r4, r, x, Y, All
out .= "replace_cs=" r4 ";EL=" ErrorLevel "`n"
StringCaseSense, Off
ErrorLevel = 55
StringReplace, r5, r, X, Y, UseErrorLevel
out .= "replace_uel=" r5 ";EL=" ErrorLevel "`n"
ErrorLevel = 55
StringReplace, r6, r, X, %A_Space%, All
out .= "replace_blank=" "[" r6 "]"
out .= ";EL=" ErrorLevel "`n"
ErrorLevel = 55
StringReplace, r8, r, ",", ",,", All
out .= "replace_comma=" r8 ";EL=" ErrorLevel "`n"

; StrReplace function
ErrorLevel = 55
fr1 := StrReplace("aXbXcX", "X", "Y")
fr2 := StrReplace("aXbXcX", "X", "Y", , 2)
fr3 := StrReplace("aXbXcX", "x", "Y", cnt3)
fr4 := StrReplace("aXbXcX", "X")
fr6 := StrReplace("aaa", "aa", "b")
out .= "strreplace=" fr1 "|" fr2 "|" fr3 "|" fr4 "|" fr6 "|cnt3=" cnt3 "`n"

; trim and left/right edges
t := "  abc  "
out .= "trim=[" Trim(t) "]|[" Trim(t, " ") "]|[" LTrim(t) "]|[" RTrim(t) "]`n"
StringLeft, lft1, t, 4
StringRight, rgt1, t, 4
StringLeft, lft2, t, -1
StringRight, rgt2, t, -1
StringLeft, lft3, t, 100
StringRight, rgt3, t, 100
out .= "lrt=[" lft1 "]|[" rgt1 "]|[" lft2 "]|[" rgt2 "]|[" lft3 "]|[" rgt3 "]`n"
StringTrimLeft, tl, t, 100
StringTrimRight, tr, t, 100
out .= "trims=" "[" tl "]|" "[" tr "]" "`n"

; conditionals
a := "abc"
b := "ABC"
IfEqual, a, b
    out .= "ifequal=Y|"
IfNotEqual, a, b
    out .= "ifnotequal=Y|"
IfEqual, a, abc, C
    out .= "ifequalc=Y|"
IfNotEqual, a, abc, C
    out .= "ifnotequalc=Y|"
IfInString, a, B
    out .= "ifin=Y|"
IfNotInString, a, B
    out .= "ifnotin=Y|"
StringCaseSense, On
IfInString, a, B
    out .= "ifinc=Y|"
IfNotInString, a, B
    out .= "ifnotinc=Y|"
StringCaseSense, Off
x := 2
IfEqual, x, 2
    out .= "ifeq_num=Y|"
IfLess, x, 10
    out .= "ifless_num=Y|"
y := "10"
IfLess, x, y
    out .= "ifless_mix=Y|"
Else
    out .= "ifless_mix=N|"
IfGreater, x, 1
    out .= "ifgreater=Y|"
IfGreaterOrEqual, x, 2
    out .= "ifge=Y|"
IfLessOrEqual, x, 2
    out .= "ifle=Y|"
if x between 1 and 3
    out .= "ifbetween=Y|"
if x between 2 and 2
    out .= "ifbetween_max=Y|"
if x not between 3 and 4
    out .= "ifnotbetween=Y|"
out .= "`n"

; StringUpper/Lower with non-ASCII and title
w := Chr(233) . "x" . Chr(201) . "Y"
StringUpper, w1, w
StringLower, w2, w
StringUpper, w3, w, T
StringLower, w4, w, T
out .= "unicode=" Asc(w1) "," Asc(SubStr(w1,2,1)) "," Asc(w2) "," Asc(w3) "," Asc(SubStr(w3,2,1)) "," Asc(w4) "`n"

FileAppend, %out%, %A_ScriptDir%\probe-strings.txt
ExitApp
