; The bounds of NumGet and NumPut of the v1: the capacity of the variable
; includes the terminator, a low address answers the empty text, and a
; write or a read past the capacity answers the empty text.
;
; Measured on the binary of v1.1.37.02 and read in `script2.cpp`
; (`BIF_NumGet`, `BIF_NumPut`): `VarSetCapacity(b, 16, 0)` gives the
; variable the byte capacity 18 (the sixteen characters and the
; terminator), so the byte at the offset 17 is the last one that the check
; allows (`target + size == right_side_bound`), and the offset 18 answers
; the empty text; the same holds for NumPut, whose answer for a write
; that is refused is the empty text.
;
; The answer of this probe is `probe-num-bounds.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-num-bounds.txt
out := ""

b := ""
VarSetCapacity(b, 16, 0)
NumPut(0x41, b, 0, "UChar")
NumPut(0x42, b, 15, "UChar")
out .= "get=" NumGet(b, 0, "UChar") "|" NumGet(b, 15, "UChar") "|" NumGet(b, 16, "UChar") "|" NumGet(b, 17, "UChar") "|" NumGet(b, 18, "UChar") "`n"
out .= "wide=" NumGet(b, 14, "UShort") "|" NumGet(b, 15, "UShort") "|" NumGet(b, 17, "UShort") "|" (NumGet(b, 14, "UInt") = 0) "|" NumGet(b, 15, "UInt") "`n"
out .= "put16=" (NumPut(0x43, b, 16, "UChar") != 0) "|" NumGet(b, 16, "UChar") "`n"
out .= "put18=[" NumPut(0x44, b, 18, "UChar") "]|" NumGet(b, 18, "UChar") "`n"
out .= "low=([" NumGet(0) "][" NumGet(0, 0, "Int") "][" NumGet(65535, 0, "UChar") "][" NumPut(1, 0, "Int") "])`n"
out .= "raw=" NumGet(b, 100, "Int") "`n"

FileAppend, %out%, %A_ScriptDir%\probe-num-bounds.txt
ExitApp
