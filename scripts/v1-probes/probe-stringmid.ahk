; StringMid of the v1: the start counts from one (a start less than one is
; the first character), the L mode takes the length characters that end at
; the start, and a length that is left out takes the text to the end.
;
; Measured on the binary of v1.1.37.02 on `abcdef`: `2, 3` is `bcd`;
; `2, 3, L` is `ab`; `2` is `bcdef`; `0, 3` is `abc`; `2, 0` is empty;
; `3, 99` is `cdef`; `4, , L` is `abcd`; `7, 2, L` is `f`; `2, -1` is
; empty; `7, 2` is empty.
;
; The answer of this probe is `probe-stringmid.txt` next to it.

s := "abcdef"
StringMid, o1, s, 2, 3
StringMid, o2, s, 2, 3, L
StringMid, o3, s, 2
StringMid, o4, s, 0, 3
StringMid, o5, s, 2, 0
StringMid, o6, s, 3, 99
StringMid, o7, s, 4, , L
StringMid, o8, s, 7, 2, L
StringMid, o9, s, 2, -1
StringMid, o10, s, 7, 2
out := "o1=" o1 " o2=" o2 " o3=" o3 " o4=" o4 " o5=" o5 "`n"
out .= "o6=" o6 " o7=" o7 " o8=" o8 " o9=" o9 " o10=" o10 "`n"
FileAppend, %out%, %A_ScriptDir%/probe-stringmid.txt
ExitApp
