; The increment and the decrement of the v1: the non-numeric target, the
; pure number of a text with spaces, and the float with its six digits.
;
; Measured on the binary of v1.1.37.02 and read in `script_expression.cpp`
; (`SYM_PRE_INCREMENT` and the company):
; - a target that is not a pure number is made blank and the result is the
;   empty text (`t := "abc"`, `c := t++`: both are empty; `"5abc"` too);
; - a pure number with spaces is the number (`" 5 "`): the post operator
;   answers 5 and the variable becomes 6;
; - a float adds one as a float and the post operator answers the old
;   float, which is formatted with six digits (`5.500000`, then
;   `6.500000`);
; - a whole number adds one as a whole number.
;
; The answer of this probe is `probe-incdec.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-incdec.txt
out := ""

t := "abc"
c := t++
out .= "t1=[" c "][" t "]`n"
t := "5abc"
c := t++
out .= "t2=[" c "][" t "]`n"
t := " 5 "
c := t++
out .= "t3=[" c "][" t "]`n"
t := ""
c := t++
out .= "t4=[" c "][" t "]`n"
c := t--
out .= "t4d=[" c "][" t "]`n"
f := 5.5
e := f++
out .= "f1=[" e "][" f "]`n"
g := f--
out .= "f2=[" g "][" f "]`n"
h := ++f
out .= "f3=[" h "][" f "]`n"
s := "5"
a := s++
out .= "s1=[" a "][" s "]`n"
b := s--
out .= "s2=[" b "][" s "]`n"

FileAppend, %out%, %A_ScriptDir%\probe-incdec.txt
ExitApp
