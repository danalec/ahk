; The bitwise operators of the v1 with the strings, the floats and the
; shifts.
;
; Measured on the binary of v1.1.37.02 and read in `script_expression.cpp`:
; - a number is truncated to a whole number; a text that holds a pure
;   number is that number; a text that is not a number is not an operand
;   and the operator answers the empty text;
; - the shift count is the low six bits of the number: `1 << 64` is one,
;   `1 << -1` is the highest bit, and `8 >> -1` is zero;
; - `~` of a whole number that is not negative and fits in thirty-two bits
;   is of thirty-two bits, and of sixty-four otherwise;
; - the `&` of a text literal that is not a variable follows the text and
;   the address of the number joined, while the same text in parentheses
;   is the bitwise and, which answers the empty text; `&3` and `&"abc"`
;   are the empty text.
;
; The answer of this probe is `probe-bitwise.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-bitwise.txt
out := ""

out .= "and=" (0xFF & 0x0F) "|" (-1 & 0xFF) "|" (5.5 & 3) "|" ("5abc" & 3) "|" ("0x10" & 7) "|" (9223372036854775807 & -1) "|" (4294967296 & 4294967295) "`n"
out .= "or=" (1 | 2) "|" (-1 | 0) "|" (5.5 | 2) "|" ("5abc" | 2) "|" ("0x10" | 1) "|" (4294967296 | 1) "`n"
out .= "xor=" (5 ^ 3) "|" (-1 ^ -1) "|" (5.5 ^ 3) "|" ("5abc" ^ 2) "|" (4294967296 ^ 4294967296) "`n"
out .= "not=" (~0) "|" (~-1) "|" (~5.5) "|" (~"5abc") "|" (~0x100000000) "|" (~-0x100000000) "`n"
out .= "shl=" (1 << 3) "|" (-1 << 1) "|" (1 << 64) "|" (1 << -1) "|" (5.5 << 1) "|" ("5abc" << 1) "|" (4294967296 << 1) "`n"
out .= "shr=" (8 >> 2) "|" (-1 >> 1) "|" (-8 >> 1) "|" (8 >> 64) "|" (8 >> -1) "|" (5.5 >> 1) "|" ("5abc" >> 1) "|" (4294967296 >> 1) "`n"

s := "5abc"
s2 := "5"
n := 5
out .= "vars=" (s & 3) "|" (s2 & 3) "|" (n & s2) "|" (s | 2) "`n"
out .= "joined=" ("5abc" & 3) "|" (("5abc") & 3) "|" ("5" & 3) "|" (("5") & 3) "`n"
x1 := &3
x2 := &"abc"
out .= "addr=[" x1 "][" x2 "]`n"

FileAppend, %out%, %A_ScriptDir%\probe-bitwise.txt
ExitApp
