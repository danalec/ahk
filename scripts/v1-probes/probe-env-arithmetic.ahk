; The arithmetic of the EnvAdd, EnvSub, EnvMult and EnvDiv of the v1,
; without the units of the time.
;
; Measured on the binary of v1.1.37.02 (`script.cpp`, ACT_ADD/SUB/MULT/DIV):
; - A text is a float when the number at its start holds a point, and a
;   whole number otherwise; the text that is not a number is zero. The
;   point wins even with the rest of the text left out: "2.5abc" is a
;   float (2.5) and "2abc" is a whole number (2), and "1e1" without a
;   point is a whole number (1).
; - The arithmetic of a float is the double of the text (ATOF) and the
;   arithmetic of the whole numbers is the whole number of the text
;   (ATOI64): EnvMult 5 by 2.5 is "12.500000", EnvMult 5 by "2.5abc" is
;   "20.000000" and EnvDiv 7 by 2.5 is "2.800000".
; - A whole number result is a whole number and a float result keeps the
;   format of the floats of the script; the division by zero leaves the
;   variable blank.
;
; The answer of this probe is `probe-env-arithmetic.txt` next to it.

#Requires AutoHotkey v1.1
out := ""
m := 5
EnvMult, m, 2.5
a := 5
EnvMult, a, 2
b := 5.5
EnvMult, b, 2
c := 5
EnvMult, c, "2.5"
d := 7
EnvDiv, d, 2
e := 7
EnvDiv, e, 2.5
f := 5.5
EnvDiv, f, 2.5
g := 5
EnvMult, g, 0.5
h := 5
EnvMult, h, "2abc"
i := 5
EnvMult, i, "2.5abc"
j := 5
EnvMult, j, "1e1"
k := 5
EnvMult, k, "1.5e1"
l := 5
EnvAdd, l, "2.5abc"
n := 5
EnvSub, n, "2.5"
r := "5.5"
s := 2
EnvMult, r, s
t := 5
z := 0
EnvDiv, t, z
u := 5
EnvMult, u, "0x10"
out := m "|" a "|" b "|" c "|" d "|" e "|" f "|" g "|" h "|" i "|" j "|" k "|" l "|" n "|" r "|" t "|" u "`n"
out .= "var="
vals := ["0abc", "abc", "2abc", "0", "2", "1-1", "1e1", "1.5e1", "2.5abc"]
for i, v in vals
{
  x := 8
  EnvDiv, x, %v%
  out .= "[" v "]=" x ";"
}
out .= "`n"
for i, v in vals
{
  x := 8
  EnvMult, x, %v%
  out .= "[" v "]=" x ";"
}
out .= "`n"
for i, v in vals
{
  x := 8
  EnvAdd, x, %v%
  out .= "[" v "]=" x ";"
}
FileAppend, %out%, %A_ScriptDir%\probe-env-arithmetic.txt
ExitApp
