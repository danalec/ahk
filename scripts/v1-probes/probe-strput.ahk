; The `StrPut` of the v1: the address of a buffer, the measuring mode, the
; missing length, and the variable that keeps its own length.
;
; Measured on the binary of v1.1.37.02 and read in its source
; (`script2.cpp`, `BIF_StrGetPut`):
; - the address is the second parameter when it is purely numeric; a
;   second parameter that is not a number is the encoding of the measuring
;   mode only when there are two parameters, and with more parameters the
;   answer is the empty text;
; - the length that is there but blank is the length omitted, and the next
;   parameter is the encoding;
; - the write of the bytes into the memory of a variable does not change
;   the value of the variable nor its length: `StrLen` stays zero and the
;   bytes are read back with `StrGet` and `NumGet`.
;
; The answer of this probe is `probe-strput.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-strput.txt
out := ""

b1 := ""
VarSetCapacity(b1, 16, 0)
r1 := StrPut("abc", &b1, "UTF-8")
out .= "addr_utf8=" r1 "|" StrLen(b1) "|" StrGet(&b1, "UTF-8") "|" VarSetCapacity(b1) "|" NumGet(&b1, 0, "UInt") "`n"

b2 := ""
VarSetCapacity(b2, 16, 0)
r2 := StrPut("abc", &b2, , "UTF-8")
out .= "missing_len=" r2 "|" StrLen(b2) "|" StrGet(&b2, "UTF-8") "`n"

b3 := ""
VarSetCapacity(b3, 16, 0)
r3 := StrPut("abc", &b3, "UTF-16")
out .= "addr_utf16=" r3 "|" StrLen(b3) "|" StrGet(&b3, "UTF-16") "`n"

b4 := ""
VarSetCapacity(b4, 16, 0)
r4 := StrPut("abc", &b4, "UTF-8")
r5 := StrPut("xy", &b4, 16, "UTF-8")
out .= "overwrite=" r4 "|" r5 "|" StrGet(&b4, "UTF-8") "|" StrLen(b4) "`n"

s1 := ""
r6 := StrPut("abc", s1, "UTF-8")
out .= "noref3=[" r6 "]|" StrLen(s1) "`n"
s2 := ""
r7 := StrPut("abc", s2)
out .= "noref2_empty=[" r7 "]`n"
s3 := "UTF-8"
r8 := StrPut("abc", s3)
out .= "noref2_enc=[" r8 "]`n"
r9 := StrPut("abc", "UTF-8")
out .= "lit_enc=[" r9 "]`n"
r10 := StrPut("abc", "UTF-16")
out .= "lit_utf16=[" r10 "]`n"
r11 := StrPut("abc", 3)
out .= "lit_bad=[" r11 "]`n"

b5 := ""
VarSetCapacity(b5, 16, 0)
r12 := StrPut("", &b5, "UTF-8")
out .= "empty_src=" r12 "|" StrLen(b5) "|" NumGet(&b5, 0, "UInt") "`n"

FileAppend, %out%, %A_ScriptDir%\probe-strput.txt
ExitApp
