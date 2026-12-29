; The increment as a statement and the compound writes of the v1: the
; loose number of the command (`ACT_ADD`) against the pure number of the
; expression.
;
; Measured on the binary of v1.1.37.02 and read in `script.cpp`:
; - a line that is only `a++`, `++a`, `a--` or `--a` is the ACT_ADD or
;   ACT_SUB of the variable and one: the text that does not hold a pure
;   number is read as the number at its start (`"abc"` is zero, `"5abc"` is
;   five, `"5.5abc"` is 5.5), and the result is the number;
; - the increment inside an expression requires a pure number (probe
;   `probe-incdec`);
; - `+= -= *= /=` read the number at the start of the text with the type
;   of the prefix (`IsPureNumeric(..., aAllowImpure=true)`): the hex, the
;   whole number and the float that start the text;
; - `//=`, `&=`, `|=`, `^=` and the shifts are expressions: a text that is
;   not a pure number makes the variable the empty text.
;
; The answer of this probe is `probe-incdec-statement.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-incdec-statement.txt
out := ""

a := "abc"
a++
out .= "a=[" a "]`n"
b := "abc"
c := b++
out .= "b=[" b "] c=[" c "]`n"
d := "abc"
++d
out .= "d=[" d "]`n"
e := "abc"
f := ++e
out .= "e=[" e "] f=[" f "]`n"
g := ""
g++
out .= "g=[" g "]`n"
h := "5abc"
h++
out .= "h=[" h "]`n"

p := "0x10abc"
p += 1
q := "1e2abc"
q += 1
r := "-5abc"
r += 1
s := "  5abc"
s += 1
t := "5abc"
t *= 2
u := "5abc"
u -= 1
v := "5abc"
v //= 2
w := "5abc"
w &= 3
x := "5.5abc"
x += 1
out .= "cmp=[" p "][" q "][" r "][" s "][" t "][" u "][" v "][" w "][" x "]`n"

FileAppend, %out%, %A_ScriptDir%\probe-incdec-statement.txt
ExitApp
