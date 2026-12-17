; The arithmetic operators of the v1 with the texts, the floats, the
; division by zero and the power.
;
; Measured on the binary of v1.1.37.02 and read in `script_expression.cpp`:
; - the text between quotes is not a number for the arithmetic; the
;   variable that holds a number is;
; - the division by zero answers the empty text, and the integer division
;   is a float when one side is a float;
; - the power: zero with a negative exponent and a negative base with a
;   fractional exponent answer the empty text; a negative base with a
;   whole exponent is the positive power negated when the exponent is
;   odd; a negative exponent gives a float;
; - the dereference of a quoted text answers the empty text.
;
; The answer of this probe is `probe-arith-ops.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-arith-ops.txt
out := ""

s := "5"
t := "abc"
n := 5
f := 5.5
out .= "add=" (s+1) "|" (t+1) "|" (1+t) "|" (n+"3") "|" (f+1) "|" ("5"+"3") "`n"
out .= "sub=" (s-1) "|" (t-1) "|" (1-t) "|" (f-1) "|" ("5"-"3") "`n"
out .= "mul=" (s*2) "|" (t*2) "|" (2*t) "|" (f*2) "|" ("5"*"3") "`n"
out .= "div=" (s/2) "|" (t/2) "|" (2/t) "|" (f/2) "|" (5/2) "|" (4/2) "|" (5/0) "|" (f/0) "`n"
out .= "intdiv=" (s//2) "|" (t//2) "|" (2//t) "|" (f//2) "|" (5//2) "|" (5//0) "`n"
out .= "pow=" (s**2) "|" (t**2) "|" (2**t) "|" (f**2) "|" (2**3) "|" (2**-1) "|" ((-2)**3) "|" (0**0) "|" (0**-1) "`n"
out .= "pow2=" ((-2)**0.5) "|" ((-2)**(1/3)) "|" ((-2)**-1) "|" (0**-2) "|" ((-2)**3) "|" ((-2)**2) "|" ((-2)**-2) "|" (4**0.5) "`n"

FileAppend, %out%, %A_ScriptDir%\probe-arith-ops.txt
ExitApp
