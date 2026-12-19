; The `StrPut` of the v1 with a length smaller than the text: the UTF-8
; writes the whole characters whose bytes fit in the room and answers zero,
; and the UTF-16 writes nothing.
;
; Measured on the binary of v1.1.37.02 and read in its source
; (`script2.cpp`, `BIF_StrGetPut`): the conversion of the machine
; (`WideCharToMultiByte`) fills the room with the characters that fit and
; returns zero, and the buffer past them keeps what it had; the UTF-16
; path checks the room first and copies nothing.
;
; The answer of this probe is `probe-strput-partial.txt` next to it.

#Requires AutoHotkey v1.1
FileDelete, %A_ScriptDir%\probe-strput-partial.txt
out := ""

b0 := ""
VarSetCapacity(b0, 16, 0)
r := StrPut("abcdef", &b0, 4, "UTF-8")
out .= "u8_4=" r "|" NumGet(&b0, 0, "UInt") "|" NumGet(&b0, 4, "UInt") "|" StrGet(&b0, "UTF-8") "`n"

b1 := ""
VarSetCapacity(b1, 16, 0)
r := StrPut("abcdef", &b1, 2, "UTF-8")
out .= "u8_2=" r "|" NumGet(&b1, 0, "UInt") "|" StrGet(&b1, "UTF-8") "`n"

b2 := ""
VarSetCapacity(b2, 16, 0)
r := StrPut("abcdef", &b2, 5, "UTF-8")
out .= "u8_5=" r "|" NumGet(&b2, 0, "UInt") "|" NumGet(&b2, 4, "UInt") "|" StrGet(&b2, "UTF-8") "`n"

b3 := ""
VarSetCapacity(b3, 16, 0)
r := StrPut("abcdef", &b3, 6, "UTF-8")
out .= "u8_6=" r "|" NumGet(&b3, 0, "UInt") "|" NumGet(&b3, 4, "UInt") "|" StrGet(&b3, "UTF-8") "`n"

t := "a" . Chr(0x4E2D) . "b"
b4 := ""
VarSetCapacity(b4, 16, 0)
r := StrPut(t, &b4, 2, "UTF-8")
out .= "mb_2=" r "|" NumGet(&b4, 0, "UInt") "|" StrGet(&b4, "UTF-8") "`n"

b5 := ""
VarSetCapacity(b5, 16, 0)
r := StrPut(t, &b5, 4, "UTF-8")
out .= "mb_4=" r "|" NumGet(&b5, 0, "UInt") "|" NumGet(&b5, 4, "UInt") "`n"

b6 := ""
VarSetCapacity(b6, 16, 0)
r := StrPut("abcdef", &b6, 4, "UTF-16")
out .= "u16_4=" r "|" NumGet(&b6, 0, "UInt") "|" NumGet(&b6, 4, "UInt") "`n"

b7 := ""
VarSetCapacity(b7, 16, 66)
r := StrPut("abcdef", &b7, 4, "UTF-8")
out .= "keep_old=" r "|" NumGet(&b7, 0, "UInt") "|" NumGet(&b7, 4, "UInt") "`n"

FileAppend, %out%, %A_ScriptDir%\probe-strput-partial.txt
ExitApp
