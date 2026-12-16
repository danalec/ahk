; The timestamp of FormatTime of the v1: the digits at the start of the
; text, up to fourteen, with the rest ignored; the fields that are left
; out default to the first of January and the time zero, and a part of a
; field at the end is its number.
;
; Measured on the binary of v1.1.37.02:
; - `0x10` is no date (the digit 0 is not a year) and the time 00:00:00;
;   with "yyyy-MM-dd" it is the empty text.
; - `2020010100000` and `20200101000000abc` are 2020-01-01 00:00:00,
;   `2020010100005` is 2020-01-01 00:00:05 and `20200101005` is
;   2020-01-01 00:05:00.
; - `20201301000000` has no date (`00:00:00` with the time format) and
;   `20200101999999` has no time (`2020-01-01 ` with the two formats).
;
; The answer of this probe is `probe-formattime-parse.txt` next to it.

#Requires AutoHotkey v1.1
FormatTime, a, 0x10, yyyy-MM-dd HH:mm:ss
FormatTime, b, 2020010100000, yyyy-MM-dd HH:mm:ss
FormatTime, c, 20200101000000abc, yyyy-MM-dd HH:mm:ss
FormatTime, d, 2020010100005, yyyy-MM-dd HH:mm:ss
FormatTime, e, 20200101005, yyyy-MM-dd HH:mm:ss
FormatTime, f, 20201301000000, yyyy-MM-dd HH:mm:ss
FormatTime, g, 20200101999999, yyyy-MM-dd HH:mm:ss
FormatTime, h, 0x10, yyyy-MM-dd
FileAppend, % "a=[" a "] b=[" b "] c=[" c "] d=[" d "] e=[" e "] f=[" f "] g=[" g "] h=[" h "]`n", %A_ScriptDir%/probe-formattime-parse.txt
ExitApp
