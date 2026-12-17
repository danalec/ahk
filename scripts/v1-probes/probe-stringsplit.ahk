; StringSplit of the v1: the pseudo-array <name>0 (the count) and
; <name>1..N (the parts), and <name> itself left alone.
;
; Measured on the binary of v1.1.37.02: `a-b-c` split at `-` is the count 3
; and the parts `a`, `b`, `c`; the delimiters that are blank make every
; character a part; `a--b-` keeps the empty parts; the OmitChars are cut
; from both ends of every part; an empty text has the count 0.
;
; The answer of this probe is `probe-stringsplit.txt` next to it.

a := "a-b-c"
StringSplit, p, a, -
b := "a--b-"
StringSplit, q, b, -
c := "a-b-c"
StringSplit, r, c, -, b
e := ""
StringSplit, s, e, -
keep := "old"
StringSplit, keep, a, -
out := "p=" p " p0=" p0 " p1=" p1 " p2=" p2 " p3=" p3 "`n"
out .= "q0=" q0 " q1=" q1 " q2=" q2 " q3=" q3 " q4=" q4 "`n"
out .= "r0=" r0 " r1=" r1 " r2=" r2 " r3=" r3 "`n"
out .= "s0=" s0 "`n"
out .= "keep=" keep "`n"
FileAppend, %out%, %A_ScriptDir%/probe-stringsplit.txt
ExitApp
