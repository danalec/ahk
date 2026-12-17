; The occurrence, the starting place and the empty needle of the InStr of
; the v1.
;
; Measured on the binary of v1.1.37.02:
; - The occurrences are counted without overlapping, from the left and
;   from the right: the second occurrence of "aa" in "aaaa" is the second
;   pair from the left (three) and the first pair from the right (one).
; - The occurrence is the whole number at the start of the text ("2abc"
;   is two, "2.9" is two), and the occurrence that is zero or less is the
;   zero -- the `InStr("abcabc", "a", 1, 1, 0)` is zero.
; - The starting place that is zero or less searches from the right: the
;   zero is the end of the text, minus one is one unit before the end, and
;   the occurrence counts from the right.
; - The needle that is empty is at the starting place when the search is
;   from the left (two for the place two, and zero beyond the end of the
;   text); when the search is from the right it is one place after the
;   end of the part that the place leaves (four for "abc" with the place
;   zero, three with minus one, one with minus three, and zero with minus
;   four and below).
; - The occurrence that is zero or less makes the empty needle the zero.
;
; The answer of this probe is `probe-instr.txt` next to it.

#Requires AutoHotkey v1.1
e := ""
out := ""
out .= InStr("aaaa", "aa", 1, 1, 2) "|" InStr("aaaa", "aa", 1, 1, 3) "|" InStr("abababa", "aba", 1, 1, 2) "`n"
out .= InStr("aaaa", "aa", 1, 0, 1) "|" InStr("aaaa", "aa", 1, 0, 2) "|" InStr("aaaa", "aa", 1, 0, 3) "|" InStr("aaaa", "aa", 1, 0, 4) "`n"
out .= InStr("aaaa", "aa", 1, -1, 1) "|" InStr("aaaa", "aa", 1, -1, 2) "|" InStr("aaaa", "aa", 1, -2, 1) "|" InStr("aaaa", "aa", 1, -2, 2) "`n"
out .= InStr("aaaa", "aa", 1, 1, "2abc") "|" InStr("aaaa", "aa", 1, 1, "2.9") "|" InStr("aaaa", "aa", 1, 1, "-1") "|" InStr("aaaa", "aa", 1, 1, 0) "`n"
out .= InStr("aaaa", "aa", 1, 0, "1abc") "|" InStr("aaaa", "aa", 1, 0, "2abc") "|" InStr("aaaa", "aa", 1, 0, 2.9) "|" InStr("aaaa", "aa", 1, 0, -1) "`n"
out .= InStr("abc", "a", 1, 1, 0) "|" InStr("abc", "a", 1, 1, -1) "|" InStr("abc", "a", 1, 1, 1.9) "|" InStr("abc", "a", 0, 0, 1) "`n"
out .= InStr("abc", e) "|" InStr("abc", e, 1, 1, 0) "|" InStr("abc", e, 1, 0, 2) "|" InStr("abc", e, 1, 0, 0) "|" InStr("abc", e, 1, -1, 1) "`n"
out .= InStr("abc", e, 1, 2, 1) "|" InStr("abc", e, 1, 2, 2) "|" InStr("abc", e, 1, -3, 1) "|" InStr("abc", e, 1, -4, 1) "|" InStr("abc", e, 1, 5, 1) "|" InStr("abc", e, 1, 4, 1) "`n"
out .= InStr("abcabc", "b", 1, -1, 2) "|" InStr("abcabc", "b", 1, -2, 1) "|" InStr("abcabc", "b", 1, 0, 2) "|" InStr("abcabc", "a", 0, 0, 1) "`n"
out .= InStr("abcabc", "A", 0) "|" InStr("abcabc", "A", 1) "|" InStr("abcabc", "bc", 1, 2) "|" InStr("abcabc", "bc", 1, 2, 2) "`n"
x := 2
out .= InStr("aaaa", "aa", 1, x, 2) "|" InStr("aaaa", "aa", 1, x - 2, 2) "`n"
FileAppend, %out%, %A_ScriptDir%\probe-instr.txt
ExitApp
